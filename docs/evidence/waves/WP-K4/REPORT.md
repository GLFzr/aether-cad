# WP-K4 报告 — 圆角可行性预检（B5c）

- **base commit**：`4aed0b889800b28fc215b6e25f5928db82982462`（`task/WP-K4` 从 master 拉出；即 `4aed0b8`，WP-S7 合并后）
- **分支**：`task/WP-K4`（未提交 master）
- **修复 commit**：`65fbaaa feat(occt): per-edge fillet feasibility precheck with structured diagnosis (B5c, WP-K4)`
- **证据 commit**：`a3d40d4 docs(evidence): WP-K4 report, proven-red record and Gate-S case drafts (B5c)`
- **merge commit**：`18fa9bf Merge branch 'master' into task/WP-K4`（收尾要求：先 `git merge master` 后再提交。期间 master 持续前进，共合并四次、均无冲突：`73a61e8` → `552f221`；`851f8ee`（WP-I5）→ `1d67386`；`ee45f95`（docs_gate 计数）→ `571f1ce`；`fe48a35`（WP-S12 STEP/IGES）→ `18fa9bf`，最终树以 `18fa9bf` 为准）
- **范围**：`crates/aether-kernel-occt/src/features.rs`（唯一产品文件）、本 WP 新增两个测试文件、`docs/evidence/waves/WP-K4/**`、`docs/evidence/gate_s/case_change_records/WP-K4.json`
- **契约**：未改动（`docs/evidence/T15.0b_contract.md` / `crates/aether-contracts/**` 0 改动）
- **报数（V3 §1 口径）**：`fixed = 1`、`resolved = 2`、`not_covered = 3`（定义见 §5 开头；本 WP 不宣称 R01/S09 整体修好）

## 1. 做了什么（逐条对应 §4.3 WP-K4 动作编号）

| # | 动作 | 落地 |
|---|---|---|
| 1 | 把解析侧 `estimate_max_safe_fillet_radius` 逻辑搬到 OCCT，**逐边预检** | `features.rs` 新增 `estimate_max_safe_fillet_radius`（逐字移植 `aether-kernel/src/healing.rs` 的公式：每条选中边取相邻各面最小正 bbox 边长，`min * 0.98`、下限 0.1 mm）。OCCT 的 `Face` 不暴露 bbox，故面 bbox 由该面各条边的折线（端点 + `approximation_segments`）重建——平面多边形顶点盒精确，曲面取弦差内的真实跨度。结果按边产出 `FilletEdgeFeasibility { edge_id, max_safe_radius_mm }`。 |
| 1 | 逐边判定 + 结构化信息 `{edges, requested_r, max_safe_r, suggestion}` | 新增公开 `FilletFeasibilityReport`（`requested_radius_mm / edges / skipped_edges / max_safe_radius_mm / suggested_radius_mm`）与 `OcctKernel::preview_fillet_feasibility`（只读、不改几何），建议半径 = 全选中边 max safe 的最小值向下取整到 0.01 mm（永不向上越界）。 |
| 1 | 超限边剔除（不整体失败） | `apply_fillet` 在 `BRepFilletAPI_MakeFillet` 之前跑 `plan_fillet_selection`：不可行边从调用中剔除，只对可行边跑 OCCT 圆角；体积不变量只按**真正被圆角的边集**判定。 |
| 2 | 全部不可行 → 显式 `Err`（原因 + 每条边 max_safe + 建议半径） | `FilletFeasibilityReport::failure_message`：`Fillet feasibility precheck refused the whole selection: …; per-edge limits: edge 1: max safe 5.880 mm; …; Suggestion: fillet(radius = 5.88mm) … No geometry was changed.` 不进 OCCT、不新增句柄、不改几何。 |
| 3 | 部分可行 → 只圆可行边，结果带 `skipped_edges`（degraded=true + reason，D17 出口） | 部分可行时返回 `Ok((handle, Some(SelfHealingWarningContract)))`：`offending_edge_ids` = 被剔除的**稠密边号**（契约 D7.3）、`reason` 以 `degraded:` 开头并写实测估算 vs 请求值、`suggested_code_patch` = 建议半径；`fallback_value_mm` = 请求半径（本路径没有缩径，降级的是选择集，reason 明写）。 |
| 4 | 不许静默降级；不许空操作成功 | 无路径返回“未改动的输入实体”：空选择仍由 `resolve_edges` 报 D15.5；全不可行报上表 Err；部分可行必带 warning；可行边圆角后仍走原 `ensure_feature_result_is_valid`（体积不增 / bbox 不涨 / 水密不退）。 |

补充：`fixed` 的含义是新增了“B5c 失败诊断 + 逐边剔除”的能力；没有任何既有测试期望值被改动（见 §4），所以 `baseline_changes/ledger.jsonl` 无需追加行。

## 2. 完成判据自检（判据 / 实测值 / 命令 / 结论）

环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K4`、`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`cargo -j 1`。复跑脚本：`docs/evidence/waves/WP-K4/run_verification.sh`。

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `occt_fillet_failure_lists_edges_and_suggests_radius` 绿（不可行边号 + 建议半径） | `test result: ok. 2 passed; 0 failed`（两文件合计 3 passed）；该测试实际输出见 `raw/green_wp_k4_tests.log` 与下文摘录 | `cargo test -j 1 -p aether-kernel-occt --features occt --test wp_k4_fillet_feasibility --test wp_k4_fillet_preview` | **通过** |
| 2 | `partially_feasible_fillet_reports_skipped_edges` 绿（部分可行 → degraded + skipped 列表） | 同上；实测 `skipped=[10]`（孔口边）、`filleted=[7]`（外棱），`degraded:` reason 含 `max safe 9.761 mm`，体积 `396073.009183013 → 387488.935718911 mm^3`（恰为 100 mm 边 r=20 的闭式去料） | 同上 | **通过** |
| 3 | 两条都有 proven-red（基线 master 上红） | base `4aed0b8`：`FAILED. 0 passed; 2 failed`，exit 101；红输出：`Fillet failed: radius=10 does not fit the local geometry on 12 edge(s): BRepFilletAPI_MakeFillet did not complete` / `Fillet failed: radius=20 … on 2 edge(s)` | 见 §3 与 `raw/proven_red_wp_k4_fillet_feasibility.log` | **通过** |
| 4 | `cargo test -j 1 -p aether-kernel-occt --features occt` 全绿 | `90 passed / 0 failed / 0 ignored`（16 个 `test result` 块，含 1 个 doc-test） | `cargo test -j 1 -p aether-kernel-occt --features occt` | **通过** |
| 5 | `cargo test -j 1 -p aether-kernel` 默认全绿 | 合并前/首个合并树 `75 passed / 0 failed / 0 ignored`（20 块）；最终合并树（合入 WP-S12 的 5 条 kernel 新测试后）`80 passed / 0 failed / 0 ignored` | `cargo test -j 1 -p aether-kernel` | **通过** |
| 6 | 既有测试一个不少 | 与 W1 冻结基线 `docs/evidence/waves/W1/list_occt.now` 比对：OCCT crate 基线 63 个测试名 → 当前 86，**missing = 0**；新增 23 条全部可解释（WP-K3 预算/生命周期 15 条 + WP-K1 2 条 + WP-S3 1 条 + WP-K4 3 条 + primitives 2 条）。`git status` 亦确认本 WP 未修改任何既有测试文件 | `python …/compare_names`（输出 `raw/test_name_diff.txt`） | **通过** |
| 7 | （仓内门禁附加）格式 / 静态检查 / 无 occt 构建 | `cargo fmt --all -- --check` exit 0；`cargo clippy -j 1 -p aether-kernel-occt --all-targets --features occt -- -D warnings` exit 0；`cargo check -j 1 -p aether-kernel-occt --no-default-features` exit 0 | 见 `raw/green_fmt_check.log`、`raw/green_clippy_occt.log`、`raw/green_occt_no_default_features.log` | **通过** |

**`git merge master` 后复跑（最终树 `18fa9bf`，master `fe48a35` = 最新 master，含 WP-S12 STEP/IGES）**：判据 1/2 的定向两文件仍是 `2 passed + 1 passed`（`raw/green_final_wp_k4_tests.log`）；判据 4 `90 passed / 0 failed / 0 ignored`（`raw/green_final_occt_full_suite.log`，16 个 `test result` 块）；判据 5 `80 passed / 0 failed / 0 ignored`（`raw/green_final_kernel_default.log`，20 块；比合并前 +5 是 WP-S12 新增的 `wp_s12_step_metadata` 测试，非失败变化）；判据 7 fmt/clippy/无 occt 构建全 exit 0（`raw/green_final_*.log`）；判据 6 的测试名比对改用最终清单（`raw/occt_test_list_final.log`），`missing = 0`（`raw/test_name_diff.txt`）。**四次合并均无冲突；除 master 新带进来的测试外，WP-K4 的 90/0 与定向 2+1 在所有合并树上逐次相同**（前几次合并树的日志保留在 `raw/green_after_merge_*.log`）。

**跨 crate 附加回归（非本 WP 必过项，供 Lead 判断影响面）**：`cargo test -j 1 -p aether-kernel --features occt` 在合并树上 `101 passed / 0 failed / 0 ignored`（20 块，exit 0，`raw/after_merge_kernel_with_occt_suite.log`）——即 `AutoKernel` 的 OCCT 桥接路径（含 `fillet_r60` 的“OCCT 失败→解析自愈”契约 D15.2 用例）未被本次预检改变。

**判据 1 实测输出摘录**（`raw/green_wp_k4_tests.log` 同源）：

```
apply_fillet: Fillet feasibility precheck refused the whole selection: the requested radius 10.000 mm
exceeds the estimated max safe radius of every selected edge (12 edge(s)); per-edge limits:
edge 1: max safe 5.880 mm; … edge 12: max safe 5.880 mm; the largest radius every selected edge
accepts is 5.880 mm; Suggestion: fillet(radius = 5.88mm) (or split the feature into several calls
with narrower selectors). No geometry was changed.
```

**判据 2 实测输出摘录**：

```
[WP-K4] partial fillet: skipped 10, filleted 7 at r = 20; volume 396073.009183013 -> 387488.935718911 mm^3;
reason: degraded: the requested fillet radius 20.000 mm is above the estimated max safe radius of 1 of 2
selected edge(s); only the 1 feasible edge(s) were filleted at the requested radius and the rest were
skipped (skipped edge ids: [10]; per-edge limits: edge 7: max safe 49.000 mm; edge 10: max safe 9.761 mm;
the largest radius every selected edge accepts is 9.761 mm). Suggestion: fillet(radius = 9.76mm) …
```

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

red commit：`4aed0b889800b28fc215b6e25f5928db82982462`（= 分支点；本次红测只把 `crates/aether-kernel-occt/src/features.rs` 回退到该 commit，测试文件保留，产品代码未改；红测在合并 master 之前采集，修复后并在最终合并树 `18fa9bf` 上复跑绿）。结构化记录：`proven_red.json`；原始日志：`raw/proven_red_wp_k4_fillet_feasibility.log`（exit 101，`0 passed; 2 failed`）。

| 编号 | 用例 | 修复前（exit 101）输出摘要 |
|---|---|---|
| (a) | `occt_fillet_failure_lists_edges_and_suggests_radius` | `the refusal must name dense edge id 1 together with its max safe radius; got: Fillet failed: radius=10 does not fit the local geometry on 12 edge(s): BRepFilletAPI_MakeFillet did not complete`（无边号 / 无 max safe / 无建议半径） |
| (b) | `partially_feasible_fillet_reports_skipped_edges` | `one of the two selected edges fits r = 20, so the request must be applied partially, not refused: "Fillet failed: radius=20 does not fit the local geometry on 2 edge(s): BRepFilletAPI_MakeFillet did not complete"`（一条边不可行 → 整单失败、0 边圆角） |

> red 采集方法：`git checkout 4aed0b8 -- crates/aether-kernel-occt/src/features.rs` → 跑上述测试 → 恢复保存好的修复版 features.rs（`git diff --stat` 复核修复已回来）。`preview_fillet_feasibility` 属新 API，红测时该测试文件不被编译（单独 test target，未选中）。

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

| 文件 | 类型 | 说明 |
|---|---|---|
| `crates/aether-kernel-occt/src/features.rs` | 产品（唯一） | 新增 B5c 预检：`FilletEdgeFeasibility` / `FilletFeasibilityReport` / `OcctKernel::preview_fillet_feasibility` / `plan_fillet_selection` / `estimate_max_safe_fillet_radius` / `face_min_span_mm` / `edge_polyline_box` / `floor_to_hundredth`；`apply_fillet` 改为“先逐边预检、再只对可行边圆角、部分可行带降级记录”；模块文档补 B5c 条目；4 个常量。其余函数（chamfer/shell 等）0 改动。 |
| `crates/aether-kernel-occt/tests/wp_k4_fillet_feasibility.rs` | 新增测试（2 条 = 两条完成判据） | 只用既有公开 API（`create_box`/`create_cylinder`/`boolean_op`/`query_selector`/`apply_fillet`/`solid_metrics`/`handle_count`），因此在 base commit 上也能编译 ⇒ proven-red 是断言失败而不是编译失败。 |
| `crates/aether-kernel-occt/tests/wp_k4_fillet_preview.rs` | 新增测试（1 条，附加） | 钉住结构化报告：12 条边每条 `max_safe=5.88`、`skipped=12`、`suggestion<=max_safe`、预览不改几何/不新增句柄。 |
| `docs/evidence/waves/WP-K4/**` | 证据 | `REPORT.md`、`proven_red.json`、`run_verification.sh`、`raw/`（红/绿日志、测试名比对、case 草案）。 |
| `docs/evidence/gate_s/case_change_records/WP-K4.json` | 新增记录 | Gate-S 用例**草案**的登记（`tools/gate_s/**` 0 改动，见 §5-5）。 |
| 契约（`T15.0b_contract.md`、`crates/aether-contracts/**`） | **0 改动** | 遵循红线 2。 |

**行为变化（有意，需 Lead 知悉）**

1. OCCT 侧“全不可行”的圆角请求现在在 `BRepFilletAPI_MakeFillet` **之前**就 `Err`，错误文案从 `Fillet failed: …` 变成带边号/max safe/建议半径的诊断。既有测试 `fatal_defects.rs::fillet_r49_succeeds_and_r60_errors` 仍绿：r=49 仍成功（估计上限恰为 49.0，含 1e-9 相对松弛），r=60 仍是 `Err` 且文案仍含 `Fillet`（新文案以 `Fillet feasibility precheck` 开头）——没有改任何断言。
2. OCCT 侧“部分可行”的圆角请求由“整单失败”变为“只圆可行边 + `Some(SelfHealingWarningContract)` 降级记录”。既有测试里没有“部分可行”的选择集，故无既有断言受影响；这是本 WP 的新行为。
3. 合法请求（所有选中边都可行）与改动前完全一致：同一 OCCT 调用、`warning = None`。全量 OCCT 套件 90/90 绿、解析默认套件 75/75 绿佐证无回归。

**未触碰**：`tools/gate_s/**`（红线 3）、`crates/aether-contracts/**`、`aether-kernel` 产品代码（`exact_features.rs` 也未改——估算是逐字移植而非调用）、`apps/**`、既有测试文件。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

**报数口径**：`fixed = 1`（新增 B5c 逐边预检 + 失败诊断能力，对应 R01/B5 的“可中止 + 明确错误 + 建议”动作）；`resolved = 2`（R01 的 B5c 诊断半：不可行请求显式拒绝并给边级诊断；S09 的 OCCT 侧“部分可行也整单失败”半：改为部分执行 + 显式降级）；`not_covered = 3`（下述 1、5、6 三条）。

1. **【需要 Lead 决策】产品快照拿不到 OCCT 侧的降级记录**：`AutoKernel::apply_fillet_impl` 在 OCCT-owned 与“解析基座桥接 OCCT”两条路径上都是 `Ok((…, None))`（`crates/aether-kernel/src/auto_kernel.rs:630/647`），本 WP 在 `features.rs` 返回的 `Some(SelfHealingWarningContract)` 被丢弃；`aether-lang/src/evaluator.rs:997` 又把它解构成 `(h, _)`。结果是：**OCCT 侧部分可行圆角在产品快照里仍看不到 `degraded`**。接线需要改 `auto_kernel.rs`（和/或 evaluator）——不在本 WP write scope，按红线停手上报。本 WP 的验收测试位于 OCCT kernel 层，已证明内核层诚实；产品层诚实需后续 WP。
2. **`feature_tag` 传不进 `features::apply_fillet`**：`OcctKernel::apply_fillet_with_deadline` / trait impl 都在 `lib.rs` 里把 tag 丢掉（形参名 `_feature_tag`，且不转发），所以降级记录的 `feature_name` 只能写常量 `"fillet"`。要带真实 tag 需改 `lib.rs`（不在 write scope）。
3. **D17 `RepresentationHonesty` 装不进冻结的 trait 签名**：`GeometryKernelTrait::apply_fillet` 返回 `Result<(u64, Option<SelfHealingWarningContract>), String>`，没有五字段结构的位置。本 WP 的降级记录因此走既有 D15 通道：`offending_edge_ids` = skipped 稠密边号、`reason` 以 `degraded:` 开头并写“实测估算 vs 请求”、`suggested_code_patch` = 建议半径；`fallback_value_mm` = 请求半径（**没有缩径**，降级的是选择集）。若 Lead 要求快照级 D17 五字段，需要契约/签名变更（红线外）。
4. **估算器保真度**：这是解析侧 bbox 代理的逐字移植，不是“滚动球一定放得下”的证明。已知边界：① 曲面的面跨度用弦近似（⌀10 孔口的估计是 9.761 mm 而非 10 mm，偏保守）；② 凹边圆角用同一公式（小半径无碍，大半径凹圆角可能被保守拒绝）；③ 多圆角相互干涉不在估算内（例如 6 mm 板 12 边同时在 5.88 mm 以下仍会被 OCCT 拒绝——由既有 `invalid fillet result` 不变量兜底，不会出错数）。
5. **Gate-S 用例未集成**：按红线 3 未改 `tools/gate_s/**`。草案在 `docs/evidence/waves/WP-K4/gate_s_cases/wp_k4_cases_draft.json`，登记在 `docs/evidence/gate_s/case_change_records/WP-K4.json`。两条草案的期望是“OCCT 构建下不可行/部分可行的圆角必须在 evaluate 结果里带 `degraded: true`（或显式拒绝）”——**在完成第 1 条接线之前，它们会把当前产品路径判成 LIE**，因此暂不并入 Gate-S；建议与第 1 条同一后续 WP 一起集成。
6. **性能与真实大件未复测**：预检对每个相邻面做一次折线采样（39 条边以内可忽略；469 边真实零件未测）。R01 的另一半（469 边圆角耗时 177 s / 0 快照）依赖 WP-K3 的预算中止，本 WP 只在 precheck 前后各加了一个 `check_deadline`，**没有**在真实零件上复跑 177 s 场景。
7. **`preview_fillet_feasibility` 是新公开 API**：只读、不改几何、不新增句柄；如 Lead 不希望扩大公开面，可降级为 `pub(crate)`（但附加测试需要它，亦可删该测试）。
8. **验证边界**：必过命令只覆盖 `aether-kernel-occt` 与 `aether-kernel` 两个 crate；`aether-app --features occt` 的 OCCT 路由测试（如 `export_roundtrip_gate`、`occt_capability_eval`）本 WP 未复跑。已逐条读过其 fillet 用例：`box-shell-fillet` r=1、`box-fillet` r=6（100x80x50，估计 49）、`the_fillet_is_a_true_rolling_ball_arc…` r=6（同上），均在可行域内，预期不受影响；但这是推断而非实测。
