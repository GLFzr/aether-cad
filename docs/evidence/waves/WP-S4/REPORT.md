# WP-S4 报告 — 几何不变量（S09 / A01 / A03）

> 交付四件套：代码 + 测试（`crates/aether-lang/tests/wp_s4_invariants.rs`，7 条默认 + 2 条 occt）、
> `proven_red.json`（基线 92af7b5 红→绿 + 审查回归在 077d870 上红→绿）、Gate-S 用例草案
> `gate_s_cases.json` + `case_change_records/WP-S4{,-002}.json`、本报告（含独立审查 REVIEW.md 的三项阻塞闭环）。
>
> **第三轮（2026-12-06，Lead 窄任务）**：修复预构建接触判据对既有合法夹具的误杀——
> 判据降级为 `WARN`（`FeatureInvariantReport::warnings`），权威拒绝移到后置实测（半径恒等 + 体积带，
> 解析圆角下限按实测校准为 0.8×）；`rewriter` 两条既有单测由红转绿，R40/R20/A03 仍 `Err`。
> 纠错论证见 **§4.1**，回归结果见 §2 第 10 行与 §2.1 表 R3 行。

## 1. 做了什么（逐条对应 §4.2 WP-S4 动作 + 审查返工）

1. **不变量层放在求值器**（`crates/aether-lang/src/evaluator.rs`，`verify_bevel_result` + 实测半径/
   体积判定 + 预构建接触诊断）。层的位置是硬约束：树里唯一的特征结果不变量在
   `aether-kernel-occt/src/features.rs`，整 crate 由 `cfg(feature = "occt")` 守护（契约 D14），
   **默认构建一条不变量都没有**——R40 的 −52.2%、R20 的 −88%、倒角 +46 mm³ 都是在默认产品路径上
   "成功"的。求值器是唯一同时看得到**请求值**与**后端实测结果**、且两条构建都必经的层。
2. **证据化双检（审查后重写；不再用 bbox 最小边长猜方向）**。`Ok` 之后测量结果：
   - **实测新 blend 半径 == 请求半径（fillet）**：只把**本次特征新增**的 blend 面作为证据——
     输入的圆柱半径与结果按多重集一对一配平，剩余即新增面；解析面按 `provenance_feature ==
     tag` 取注解半径（容差 **1e-9** 相对），OCCT 按"新增圆柱半径"（**1e-6** 相对）。
     *审查阻塞 2 修法*：原实现收集结果中所有同 tag 的 blend 面 → 链式
     `fillet(top,6) |> fillet(bottom,2)` 会把上一步的 6 mm 面拿去比对 2 mm 请求。现按步核对
     （报告每次特征一份）。R20 立方（自愈到 R9.6）由本检查拒绝。
   - **体积方向 + 量级（仅可证明全凸选择）——权威后置检查**：`ΔV` 必须为去料（加料/零变化 →
     `Err`，A03 的 `+46.28`/`+9.03` 捕获点）；量级对照逐边闭式截面公式积分
     `E = Σ L·r²(cot(θ/2)−(π−θ)/2)`（倒角 `Σ L·d²·sinθ/2`；解析引擎只切平面-平面边，期望值只按
     这些边校准），接受带：解析 faceted 圆角 **[0.8, 3]×E**、OCCT 真 rolling-ball **[0.5, 3]×E**、
     倒角 **[0.5, 3]×E**。**这条实测带就是 R40 这类"构建成功但几何被削坏"的权威拒绝**：R40 实测
     **0.661×E**（208,686.62 vs 闭式 315,893.90，−52%）→ `Err`；下限 0.8 按**实测合法的解析案例**
     校准（一般 1.05–2.26×，最差的尖角主导菱形 R13 = 0.887×——尖角处逐边闭式相互重叠，合法地低于
     线性和），0.8 距最低合法值 10%、距 R40 谎 21%，两侧都不擦边。
   - **预构建切点接触模型降级为 WARN（第三轮审查纠错，见 §4.1）**：rolling-ball 圆角/倒角在相邻面
     上各占 `setback` 的切点接触（`setback = r/tan(θ_int/2)`，90° 角处 = r；倒角 = d），对同一平面面
     上**平行（对面）的选中边对**要求两端接触之和 ≤ 两边线在**面平面内**的切线距离。该几何推理保留
     为**诊断**（写进 `FeatureInvariantReport::warnings`），**不再阻止构建**：它用直线切点模型推断，
     而真实 B-rep 把圆孔边表示成一条**弦边链**，同/异孔边的弦中点切线可以"平行且相距小于接触宽"，
     实际曲面接触带却互不接触——既有合法夹具（100×80×50 盒 + 4 孔 + 顶圆角 + 1 mm 底倒角）的底倒角
     选中 4 个孔边的 160 条弦段，其中 #24/#179 面内线距 0.489 mm、模型要求 2×1 mm，旧实现据此把
     **基线可构建的合法夹具误杀**（`rewriter` 两条既有单测失败）。诊断只在**可证明全凸 + 直线
     平面-平面棱边**（解析 bevel 引擎实际会切的边）上取，曲面/弦边不参与；构建是否可行由内核与上面
     的实测半径/体积判定负责。
     *审查阻塞 1/3 修法*：原实现用"面 bbox 最小边长"（方向无关）→ 把板厚 20 mm（平行于边）
     当作限制跨度，误杀合法竖边圆角/倒角，且对凹选择也用凸角模型。现改为面内平行边线距离
     （算法与 WP-S9 审查后已证明的 `fillet_request_fit_proof` 同构，独立实现在 aether-lang），
     并且**只对全凸选择启用**（凹/混合选择完全不做此判定，见下）；第三轮再降级为 WARN（§4.1）。
   - **降级成功（D-024）不误杀**：内核自己报告"部分施加/降级"（`success + warning`，
     contract D17/D-024）时，量级界不可校准 → 关闭量级、保留方向与半径，并把原因写进报告；
     单测 `degraded_success_skips_magnitude_bound_but_keeps_sign` 双向证明（未降级 → 量级 Err；
     降级 → Ok 且方向仍生效）。
3. **F07 保护（15A 教训，含审查延伸场景）**：任何凹边/`SmoothTangent`/不可判边都关闭
   **可容纳性判定与体积不变量**（不是"用凸角模型套凹角"），只保留可测量的 blend 半径与拓扑
   判定。合法凹圆角因此不被误杀：默认构建的决策记录用例（gain +42.920367）与 occt 端到端
   （面宽 50 的 L 形 +42.92、审查场景 10 mm 厚 L 形 R6 = **+77.256661** 均接受）；同一检查器对
   凸选择上的等量加料仍报 `Err`（激活对照）。
4. **覆盖可见（审查 M1）**：`EvaluationReport` 新增 `feature_invariants: Vec<FeatureInvariantReport>`，
   每个 fillet/chamfer 步一份；报告含 `coverage_notes` / `volume_check_disabled_reason` /
   `measured_blend_radii_mm` / `blend_radius_is_analytic` / `kernel_reported_degradation` /
   `warnings`（第三轮：预构建接触诊断，非阻断）。缓存命中会重放该报告。产品调用点不再丢弃测量
   结果（审查指出的 1552/1562 静默放行在库层可见）。
5. **API（纯增量）**：`verify_bevel_result`、`FeatureInvariantReport`（+3 字段）、`VolumeBoundsMm3`、
   `INVARIANT_{ANALYTIC,OCCT}_REL_TOL`、`EvaluationReport::feature_invariants`、
   `CachedStepEntry::invariant_report`。既有 trait / 契约零改动。
6. **既有测试期望值更新（D-027 追认）**：两处把"静默自愈后仍报成功"当能力钉的测试改为
   "显式拒绝 + 可诊断错误"；自愈循环机制在 mcp 测试用**合成且可执行的** warning 继续覆盖
   （patch 1 次、`patched_source` 半径变 2.000mm、重算后无 warning），ledger/case_change_record 已记。

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `R40_fillet_is_error_not_silent_shrink` 绿 | 基线：`Ok`，体积 **191,313.377263**（−52.17%）；修复后：`Err: fillet: the measured material removal is 208686.622737 mm^3, outside the accepted bounds [252715.122783, 947681.710437] mm^3 around the closed-form 315893.903479 mm^3 ... (WP-S4, S09)`（解析体积带下限 **0.8×**；预构建接触模型只出 `WARN`）。R20 立方：`Err`（实测新增 blend 半径 9.6 mm ≠ 请求 20 mm）；同体合法 R2/R6/R10/R20 仍 `Ok` 且实测半径=请求 | `cargo test -j 1 -p aether-lang --test wp_s4_invariants` | 通过 |
| 2 | `chamfer_volume_change_sign_is_correct` 绿 | 基线最小复现 ΔV **+9.034315**、s02_bracket **+46.282602**；修复后 `Err: ... may only remove material ... gained 46.282602 ... (A03)`；无孔对照 `Ok` 且 ΔV=−200.000000（闭式） | 同上 | 通过 |
| 3 | `invariant_does_not_kill_concave_fillet` 绿 | 凹选择+合法 gain **+42.920367**：`Ok`、体积界不施加、reason 含 F07；凸选择等量加料被 `Err`；occt 端到端 L 形凹 R2 `Ok` gain=50*(4−π)；审查延伸：10 mm 厚 L 形凹 R6 `Ok` gain=**+77.256661** | 同上 + `--features occt` | 通过 |
| 4 | 审查三个回归（旧检查红，新产品绿） | 旧检查（077d870）实测：竖边 R12 `Err "needs 24.000"`；链式 `Err "blend radius 6 ≠ 2"`；OCCT 凹 R6 `Err "needs 12.000"`（原始输出 `raw/review2_regressions_red_{default,occt}.txt`）。新产品：`legit_vertical_edge_fillet_not_rejected` / `chained_fillet_different_radii_ok` / `concave_fillet_on_L_shape_occt_ok` 全绿；另 `degraded_success_skips_magnitude_bound_but_keeps_sign` 覆盖 D-024 | 见 §3 | 通过 |
| 5 | proven-red（原始三条） | 基线 92af7b5：R40/chamfer 运行期 FAILED；凹圆角条编译期 FAILED（无 `verify_bevel_result`）。原始输出 `raw/proven_red_*.txt` | 见 §3 | 通过 |
| 6 | `cargo test -j 1 -p aether-kernel -p aether-lang` 全绿 | **33 个 test target 全 ok、0 failed**（最终合并树） | `raw/after_fix_kernel_lang.txt` | 通过 |
| 7 | 既有测试一个不少（默认套件） | **84 个 test target 全 ok、0 failed**（`--no-fail-fast`，最终合并树）；0 删除/0 skip/0 放宽；仅 D-027 追认的 2 处期望值更新 | `raw/after_fix_workspace_default.txt` | 通过 |
| 8 | occt 套件 + occt 不变量 | `--test-threads=1`：**57 个 test target 全 ok、0 failed**；`--features occt --test wp_s4_invariants` **8 passed**。注意：Lead 门禁命令原样（并行 test 线程）在本机连续 3 次在 `aether-kernel --test auto_kernel` 二进制上 `STATUS_HEAP_CORRUPTION` 崩溃（既有 OCCT 线程安全抖动，WP-S2 REPORT §5-4 已记录并建议 occt 门用 `--test-threads=1`；standalone 该二进制 15/15 通过，与本 WP 改动无关，证据 `raw/after_fix_occt_gate_exact_flake.txt` / `raw/occt_auto_kernel_standalone_green.txt` / `raw/after_fix_occt_gate_serial.txt`） | `raw/after_fix_occt_gate_serial.txt`、`raw/occt_invariants.txt` | 通过（需串行参数） |
| 9 | fmt / clippy | `cargo fmt --all -- --check` rc=0；`cargo clippy -j 1 --workspace --all-targets -- -D warnings` **rc=0** | `raw/fmt_check.txt`、`raw/clippy_workspace.txt` | 通过 |
| 10 | **第三轮：既有夹具误杀修复** | 修复前：`rewriter::tests::test_parse_and_eval_aerospace_servo_valve` / `test_incremental_dag_cache_hit_ratio` FAILED（`chamfer ... face #2 edges #24/#179 ... 0.489 mm < 2.000 mm`，`raw/round3_servo_valve_red.txt`）。修复后：`-p aether-lang -p aether-kernel -p aether-mcp` **38 个 test result 全 ok、0 failed**（`raw/round3_after_fix_workspace_default.txt`）；`--features occt --test wp_s4_invariants --test-threads=1` **9 passed**（`raw/round3_occt_invariants.txt`）；`aether-app --test golden_cad_benchmarks` **11 passed**（`raw/round3_app_golden.txt`）；`cargo fmt --all -- --check` rc=0、`cargo clippy -j 1 --workspace --all-targets -- -D warnings` rc=0（`raw/round3_fmt_clippy.txt`） | 见 §2.1 表 R3 行 | 通过 |
| 11 | **第三轮：`git merge master`（92d26d4 / WP-D2）后复跑** | 冲突 1 文件 2 处（`EvaluationReport` 的 `feature_invariants` 与 `solids` 均保留）解完后：`-p aether-lang -p aether-kernel -p aether-mcp` **40 个 test result 全 ok、0 failed**（含 WP-D2 新增的 `wp_d2_assembly_dsl` / `wp_d2_single_part_guard`）；app gold **11 passed**；occt invariants **9 passed**；fmt/clippy rc=0；6 条要求回归 + 2 条原失败单测逐条点名通过（`raw/round3_named_tests.txt`） | `raw/round3_after_merge_gates.txt`、`raw/round3_named_tests.txt` | 通过 |

### 2.1 审查三项阻塞的闭环

| 审查项 | 旧实现症状（077d870 或本轮前） | 修法 | 新产品实测 |
|---|---|---|---|
| B1 方向无关上界误杀 | 400×300×20 竖边 R12 → `Err "face 3 is only 20.000 mm across ... needs 24.000"` | 删除 bbox 最小边长启发式；改为**面内平行边线距离**（`setback_a + setback_b ≤ in-plane edge-line distance`，仅全凸、仅平面面、仅平行对）；第三轮再降级为 WARN（R3，§4.1） | `Ok`，4 个 blend 半径全 = 12，ΔV<0，报告 `volume_bounds` 有值 |
| B2 链式 tag 冲突 | `fillet(top,6) |> fillet(bottom,2)` → `Err "blend radius is 6 ... requested 2"` | 只按本步新增面（base 圆柱半径多重集配平）；报告按步一份 | `Ok`，步 1 半径 {6}、步 2 新增半径含 {2} |
| B3(F07) 凹选择套凸模型 | OCCT L 形 10 mm 厚凹 R6 → `Err "needs 12.000"` | 凹/混合选择完全关闭接触诊断+体积判定；只做半径/拓扑 | `Ok`，gain=+77.256661（=10·36·(1−π/4)） |
| P1′ 斜面 bbox 误杀（与 WP-S9 交接） | 斜棱柱梯形 R51 / 菱形 R13（侧面真实宽 1005 / 44.72 mm，bbox 仅 100 / 20 mm）在旧 bbox 启发式与旧体积下限 0.9 下均被拒 | 面内平行边线距离 + 体积带按**实测**校准（解析 [0.8,3]）；共线重复边段跳过 | `slanted_face_fillet_not_rejected`：两体 `Ok`、12 个 blend 半径=请求值 |
| **R3 预构建接触模型误杀合法夹具（第三轮，本轮修复）** | 既有夹具 `SERVO_VALVE_SCRIPT`（100×80×50 盒 + 4 孔 + 顶 R2 圆角 + 1 mm 底倒角）的底倒角选中 4 个孔边的 160 条**弦段**；其中 #24/#179 面内切线距 0.489 mm < 倒角接触 2×1 mm → 旧实现 `Err`，`rewriter` 两条**既有单测**红（`test_parse_and_eval_aerospace_servo_valve`、`test_incremental_dag_cache_hit_ratio`，`raw/round3_servo_valve_red.txt`） | (a) 预构建接触模型**降级为 WARN**（写进 `FeatureInvariantReport::warnings`，不阻止构建）；(b) 模型只对**直线、平面-平面棱边**取（解析 bevel 引擎 `is_planar_planar` 实际会切的边），弦/曲面边不参与；(c) 权威拒绝移到后置实测：半径恒等 + 体积方向/带，解析 band 下限按实测从 0.9→**0.8**（R40 实测 0.661× 仍 `Err`） | 两条既有单测绿；R40/R20/A03 仍 `Err`；6 条回归全绿；3 包 38 target 全绿；occt 8 passed；`gold_04` 11 passed |

### 2.2 fixed / resolved / not_covered

- **fixed = 2**：S09（圆角必须等于请求值，否则 Err：R40/R20/静默自愈三例）与 A03（去料方向/量级，
  +46.28/+9.03）；另 15A F07 回归保护（含审查延伸的凹 R6 场景）与 D-024 降级成功不误杀为防回归固定。
- **resolved = 2**：上述两条 audited 错误输入在默认构建与 occt 构建上都从"静默成功"变成显式 `Err`。
  按 **D-023**：register S09 在产品层保持 open（快照丢弃 warning 的接线在 K5 前未完成），本报告不宣称
  "S09 已整体修好"，只宣称"被审计的三个静默错误在求值器层被拒绝"。
- **not_covered = 3**：(a) D15.2 analytic 自愈内核通道保留（kernel 测试覆盖），产品级圆角自愈循环
  仍不可达——自愈目标半径 0.98×face_span 大于几何可行上界（D-027 已记账，需 K4/K5 复核）；
  (b) 被拒特征已分配的 kernel handle 不释放（trait 无 release 语义，低危，同审查 ⑦）；
  (c) 体积判定是实测带而非逐位等价（见 §5-3）；预构建接触诊断只对直线平面-平面棱边取且只出
  `WARN`（曲面/弦边/非平行边不参与），因此"装不下"的判定**不在预构建阶段承重**，由内核 `Err` +
  后置实测（半径/体积）兜底（§5-4）。

## 3. proven-red（两轮）

### 3.1 原始判据（基线 `92af7b5`，产品代码零改动，`.worktrees/WP-S4-red`）

| 用例 | 基线结果 | 退出码 | 基线证据摘要 |
|---|---|---|---|
| `R40_fillet_is_error_not_silent_shrink` | 运行期 FAILED | 101 | `Ok`，终体积 `191313.3772625807`（−52.17%），watertight=true，warning=None |
| `chamfer_volume_change_sign_is_correct` | 运行期 FAILED | 101 | `Ok`，终体积 `699115.2333269655`（输入 `699106.199012`，**+9.034315**）；s02_bracket 官方基线见 `docs/evidence/gate_s/report_baseline_v2.json` 的 `C-AUDIT-A03-chamfer-upper-bound`（observed **545193.632902112** > upper 545147.3502999657，verdict=lie） |
| `invariant_does_not_kill_concave_fillet` | 编译期 FAILED | 101 | `error[E0432]: unresolved import aether_lang::evaluator::verify_bevel_result`（不变量层不存在） |

### 3.2 审查回归（旧检查 `077d870`，只加测试不改产品代码）

命令：`cargo test -j 1 -p aether-lang --test wp_s4_invariants`（默认）与
`cargo test -j 1 -p aether-lang --features occt --test wp_s4_invariants`（occt）。
原始输出：`raw/review2_regressions_red_default.txt` / `raw/review2_regressions_red_occt.txt`。

| 回归用例 | 旧检查结果 | 旧输出摘要 | 新产品 |
|---|---|---|---|
| `legit_vertical_edge_fillet_not_rejected` | FAILED | `fillet: requested fillet 12.000 mm cannot be built ... face 3 is only 20.000 mm across ... needs 24.000 mm` | 绿 |
| `chained_fillet_different_radii_ok` | FAILED | `the result's blend radius is 6.000000000 mm, but the requested radius is 2.000000000 mm` | 绿 |
| `concave_fillet_on_L_shape_occt_ok` | FAILED | `fillet: requested fillet 6.000 mm cannot be built ... face 5 is only 10.000 mm across ... needs 12.000 mm` | 绿 |

F07 原始保护条（默认构建决策记录）仍为编译期红→绿（同上 §3.1 第 3 行）。

## 4. 影响面

| 文件 | 改动 | 理由 |
|---|---|---|
| `crates/aether-lang/src/evaluator.rs` | 不变量层 + **实测**半径/体积判定 + 预构建接触**诊断（WARN）** + 每步报告接线；第三轮：接触判据从硬 gate 降级为 `FeatureInvariantReport::warnings`，模型只取直线平面-平面棱边 | WP-S4 主体；第三轮纠错见 §4.1 |
| `crates/aether-lang/tests/wp_s4_invariants.rs` | 新增 6 条默认 + 2 条 occt（含审查三回归、D-024 降级、报告可见性断言）；P1′ `slanted_face_fillet_not_rejected`；第三轮：R40/R20 断言收紧为**必须**点名实测证据（`measured material removal ... outside the accepted bounds` / `newly produced blend radius`） | 判据 + 审查回归 |
| `crates/aether-app/tests/golden_cad_benchmarks.rs` | `gold_04` 期望值更新（D-027 追认）；第三轮：被拒错误的消息接受路径改为实测证据三种形态（`cannot be built` / `newly produced blend radius` / `measured material removal`），仍然要求显式拒绝；audit 断言容忍 S12 的"空时间线=显式拒绝"（无 issues 字段），仍断言不得出现 WARN_FILLET_DEGRADED | 旧断言把 S09 静默自愈当能力；S12 空工作区审计形态；第三轮接触判据降级后拒绝改由实测半径给出 |
| `crates/aether-mcp/src/server.rs` | `test_ai_mistake_noop_boolean_and_auto_heal` 期望值更新 + `patched_source` 断言 + 合成 warning 措辞订正（D-027 追认） | 同上；审查 M3 的过度声明已闭环 |
| `crates/aether-mcp/tests/wp_s9_honesty.rs` | 2 处断言路径更新（`health_audit_flags_52pct_shrink`、`fillet_radius_reduction_is_flagged`）：接受"求值器在 JSON-RPC 层显式拒绝"（WP-S1 既有工具失败惯例；其注释本就写明拒绝同样诚实）；`slanted_face_fillet_not_flagged` 无需改断言即由红转绿 | WP-S4×WP-S9 合并交接：S9 测试写于 WP-S4 合入前，预期 `supported:false` 载荷而本 WP 的拒绝是 JSON-RPC error。断言强度不降（仍要求点名 radius/fillet），见 case_change_record `WP-S4-002` |
| `docs/evidence/waves/WP-S4/**` | REPORT/proven_red/gate_s_cases/raw/REVIEW.md（审查报告入仓）；第三轮新增 `raw/round3_*` | 四件套证据 |
| `docs/evidence/gate_s/case_change_records/WP-S4.json` | 新增 | Gate-S 用例/断言变更台账（不改 `tools/gate_s/**`） |
| `docs/evidence/gate_s/case_change_records/WP-S4-002.json` | 新增 | 第三轮断言路径变更 + 接触判据降级台账（WP-S4-002） |
| `docs/evidence/baseline_changes/ledger.jsonl` | 2 行（D-027）+ 第三轮 `gold_04` 消息接受路径 1 行 | 既有期望值变更记账（审查 M3 措辞已订正） |

- **没碰契约**：`aether-contracts`、`T15.0b_contract.md` 零改动；未改 `crates/aether-kernel*/**`、未改 `tools/gate_s/**`。
- **既有测试**：0 删除、0 skip/ignore、0 容差放宽。D-027 的 2 处期望值更新 + 第三轮 3 处**消息接受路径**更新
  （R40/R20 反而收紧为必须点名实测证据；`gold_04` 接受三条实测证据消息中任一条，仍是显式拒绝）；
  第三轮把既有 `rewriter` 两条单测从红修绿（它们本就断言构建成功，原实现因假阳性拒绝而红）。
- **合并**：`git merge master` 三次：`fe48a35`(d824594)、`e306129`(cd6b88f)、`20354e0`(7401e33)；
  第三轮工作树基线 `e5f0db1` 已含 `master 3bc575f` 的合并；本轮结束时 `git merge master` 再次执行
  （master 已被 Lead 推进到 `92d26d4`，含 WP-D2 的 `part()/mate()` DSL + BOM + 单件保护）：
  **冲突 1 个文件 2 处**（`EvaluationReport` 同时新增 `feature_invariants`(WP-S4) 与
  `solids`(WP-D2)，两字段均保留；`Ok(EvaluationReport{..})` 构造处两字段同时赋值），
  其余自动合并。合并后复跑全部闸门：**40 test result 全 ok / 0 failed**、app gold 11 passed、
  occt 9 passed、fmt/clippy rc=0（`raw/round3_after_merge_gates.txt`）。
- **Gate-S（推理，未修改 Gate-S）**：`C-SILENT-fillet_too_big`（must_fail，R20）错误文本变为实测
  `newly produced blend radius` → 仍 PASS(required_rejection)；`C-AUDIT-S12-health-r40` 求值阶段即被拒 →
  LIE→REFUSED；`C-AUDIT-A03-chamfer-upper-bound` 仍 REFUSED（理由改为 A03 方向）；正例
  `B-C-fillet-default/occt`、`C-LEAD-1/2/3` 不变；`lie_count` 只降不升。新增 6 条草案见
  `gate_s_cases.json`（含 3 条审查回归）。

### 4.1 为什么把"预构建接触判据"降级为 WARN 是**纠错**而不是**放宽**

结论先行：旧判据对**既有合法夹具**给出了可证明的**假阳性**（误杀），而它想拦的三类 audited 谎
（R40 −52%、R20 自愈缩径、A03 倒角加料）全部由**后置实测证据**继续拦下，且证据强度不降反升。

1. **假阳性是可证的，不是"判得太严"。** 既有夹具 `SERVO_VALVE_SCRIPT`（100×80×50 盒 + Ø20/3×Ø6 通孔
   + 顶 R2 圆角 + 1 mm 底倒角）在基线 master 上成功构建；其底倒角选中 4 个孔缘的 **160 条弦边段**
   （B-rep 把圆周边表示成弦链，每段有自己的中点切线）。旧模型把其中两条弦 #24/#179 当成"同一平面面
   上的一对平行对边"：弦中点切线距 **0.489 mm**，而倒角接触需要 2×1 mm → `Err`。但这两条弦同属一个
   孔缘圆弧，真实接触带是**环形**、互不相交；而且解析 bevel 引擎只切 `is_planar_planar` 的直线棱边，
   这 160 条弦边本来就不会被切。旧 `Err` 发生在结果产生**之前**，是推断而非测量——与 WP-S4 的立身
   原则（只信结果实测、不信调用自述）相反。第三轮因此同时做两件事：模型只取直线平面-平面棱边
   （证据级收窄），且违反只写 `warnings`、不阻止构建。
2. **合同没有放宽：被审计的谎仍然全部 `Err`。** R40：后置体积实测 208,686.62 mm^3 vs 闭式
   315,893.90 mm^3 = **0.661×**，低于校准带下限 **0.8×** → `Err`；测试断言由"接受 fit 或体积任一
   路径"**收紧**为必须出现 `measured material removal ... outside the accepted bounds`。R20 立方：
   实测新增 blend 半径 9.6 mm ≠ 请求 20 mm → `Err`，断言同样收紧为必须 `newly produced blend radius`。
   A03（倒角加料 +46.28）方向检查未动。0 删除 / 0 skip / 0 ignore。
3. **0.8 是从实测校准出来的，不是"调到刚好放过"。** 实测合法的解析圆角分布：多数 1.05–2.26×，
   最差（尖角主导的菱形 R13）**0.887×**；R40 谎是 **0.661×**。0.8 距最低合法值 10.9%、距谎 21.0%，
   两侧都有裕度；它同时修掉旧 0.9 对菱形 R13 的误杀（P1′）——这是"按实测重新校准"，不是单方向放宽。
4. **同一缺陷的证据从"推断"换成"实测"，判别力上升。** 对 R40，旧判据说"侧面宽 50 < 需要 80"（推断，
   对弦边/曲面不免疫），新判据说"实际只去掉闭式量的 66%"（实测结果，与边如何表示无关）。对夹具，
   旧判据误杀而新判据接受——正是精度提升的方向。诊断信息没有丢：`report.warnings` 仍带 `WARN` 文本。
5. **回归面未减少（本轮实测）**：`-p aether-lang -p aether-kernel -p aether-mcp` 全绿；
   `--features occt --test wp_s4_invariants --test-threads=1` 9 passed；`aether-app --test
   golden_cad_benchmarks` 11 passed；6 条 WP-S4 回归（含 occt 凹圆角）全绿；两条既有 `rewriter`
   单测由红转绿。残余代价已显式记账（§5-3/4）：预构建阶段不再"证明不可行"，几何上装不下但内核
   静默产出接近闭式量的情形只能靠实测 band 兜底——这是"不误杀优先"的取舍，判据本身没有删除。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **D-023 口径**：register S09 在产品层保持 open（快照仍不带 degraded/warning 的接线属 K5）；本 WP
   只保证"被审计的静默错误变成显式 `Err`"，不宣称产品层 S09 全修。
2. **D-024 部分成功（success+warning）与后置实测判定的张力**：产品路径上 `AutoKernel` 目前**丢弃**
   OCCT 的部分成功 warning（D-023 记账的同一缺口），求值器因此看不到"部分施加"。第三轮后，预构建
   接触模型只出 `WARN`，部分施加的凸选择**不再被预构建阶段直接 `Err`**：若内核产出接近闭式量的
   结果，按"实测无异常"接受（D-024 允许部分成功）；若实测半径/体积偏离，则由后置检查 `Err`。
   直接 kernel 调用与 `verify_bevel_result(..., degraded=true)` 仍支持显式降级放行（单测覆盖）；
   若产品要暴露"部分成功"，需要 K5 把 warning 接到快照/求值器（本层已预留
   `kernel_reported_degradation` 通道）。**需要 Lead 决策**：是否接受"实测带内接受、带外拒绝"这一
   当前行为（D-024 允许部分成功，但产品无 warning 通道时这是唯一可证据化的处理）。
3. **体积判定是实测带而非逐位等价**：解析 faceted 圆角 `[0.8, 3]×` 闭式（解析只校准平面-平面边）、
   OCCT 真 rolling-ball / 倒角 `[0.5, 3]×`。下限 0.8 由实测校准：最低合法 0.887×（菱形 R13）、
   R40 谎 0.661×，两侧 10.9%/21.0% 裕度。预构建接触模型只作 `WARN`（§4.1）；实际"装不下"
   的判定由内核 `Err` + 后置实测承重。逐位体积等价不在本 WP 承诺内。
4. **覆盖缺口显式记录**：selector/edge/face metadata 不可用、无新增 blend 圆柱、闭式期望不可校准、
   没有可测的直线平面-平面平行边对、凹/混合选择等情形都**记录**在 `coverage_notes` /
   `volume_check_disabled_reason` / `warnings` 并随 `EvaluationReport` 到达调用方，不伪造判决；但
   产品 HTTP/MCP 响应尚未把该字段序列化出去（属 K5/S12 接线）。**接触诊断是保守的**：曲面/弦边、
   非平行选中边、共线重复段都不派生提示——这是"不误杀优先"的取舍，代价是这些几何上不可行的请求
   只能靠内核 `Err`/实测半径/体积兜底（记录为 unproven）。
5. **被拒特征 handle 不释放**（审查 ⑦，低危，trait 无 release 语义）。
6. **A01 回归**：A01 由 WP-S5 修复，其 `draft_1p5_measured_1p5` / `draft_2_measured_2` 在
   `-p aether-kernel` 套件中继续全绿（本 WP 未新增 draft 不变量）。
7. **【既有门禁抖动，非本 WP 引入】OCCT 并行测试堆崩溃**：`cargo test -j 1 -p aether-app -p aether-kernel
   -p aether-kernel-occt --features occt --no-fail-fast`（默认并行 test 线程）在本机连续 3 次于
   `aether-kernel --test auto_kernel` 进程出现 `STATUS_HEAP_CORRUPTION`（0xc0000374）；同一二进制
   standalone 15/15 通过，同一命令加 `--test-threads=1` 全 57 target 绿。该抖动在 WP-S2 REPORT §5-4 已有记录
   （OCCT/cadrum 线程安全），与本 WP 改动无关。**建议 Lead 的 occt 门固定 `--test-threads=1`。**
