# WP-S4 报告 — 几何不变量（S09 / A01 / A03）

> 交付四件套：代码 + 测试（`crates/aether-lang/tests/wp_s4_invariants.rs`，6 条默认 + 2 条 occt）、
> `proven_red.json`（基线 92af7b5 红→绿 + 审查回归在 077d870 上红→绿）、Gate-S 用例草案
> `gate_s_cases.json` + `case_change_records/WP-S4.json`、本报告（含独立审查 REVIEW.md 的三项阻塞闭环）。

## 1. 做了什么（逐条对应 §4.2 WP-S4 动作 + 审查返工）

1. **不变量层放在求值器**（`crates/aether-lang/src/evaluator.rs`，`verify_bevel_result` + 方向相关
   可容纳性判定）。层的位置是硬约束：树里唯一的特征结果不变量在
   `aether-kernel-occt/src/features.rs`，整 crate 由 `cfg(feature = "occt")` 守护（契约 D14），
   **默认构建一条不变量都没有**——R40 的 −52.2%、R20 的 −88%、倒角 +46 mm³ 都是在默认产品路径上
   "成功"的。求值器是唯一同时看得到**请求值**与**后端实测结果**、且两条构建都必经的层。
2. **证据化双检（审查后重写；不再用 bbox 最小边长猜方向）**。`Ok` 之后测量结果：
   - **方向相关可容纳性（上界，仅可证明全凸选择）**：rolling-ball 圆角/倒角在相邻面上各占
     `setback` 的切点接触，**沿垂直于边的面内方向**度量；`setback = r / tan(θ_int/2)`
     （θ_int 为材料内角，90° 角处 = r；倒角 = d）。同一面上有 ≥2 条选中边时要求
     `2*setback ≤ 面在该方向的宽度`，只有 1 条时要求 `setback ≤ 宽度`。面宽度用 bbox 沿
     `d = t × n` 的支撑宽度（`Σ|d_axis|·extent_axis`）——它是真实面宽的上界，**只会放宽不会
     收紧**，因此不会因低估面宽而误杀。洞：400×300×20 板竖边 R12（R=12，面宽 300/400）通过；
     R40 板（50 mm 高侧面需 80 mm 垂直接触）被拒。
     *审查阻塞 1/3 修法*：原实现用"面 bbox 最小边长"（方向无关）→ 把板厚 20 mm（平行于边）
     当作限制跨度，误杀合法竖边圆角/倒角，且对凹选择也用凸角模型。现改为方向相关，并且
     **只对全凸选择启用**（凹/混合选择完全不做此判定，见下）。
   - **实测新 blend 半径 == 请求半径（fillet）**：只把**本次特征新增**的 blend 面作为证据——
     输入的圆柱半径与结果按多重集一对一配平，剩余即新增面；解析面按 `provenance_feature ==
     tag` 取注解半径（容差 **1e-9** 相对），OCCT 按"新增圆柱半径"（**1e-6** 相对）。
     *审查阻塞 2 修法*：原实现收集结果中所有同 tag 的 blend 面 → 链式
     `fillet(top,6) |> fillet(bottom,2)` 会把上一步的 6 mm 面拿去比对 2 mm 请求。现按步核对
     （报告每次特征一份）。
   - **体积方向 + 量级（仅可证明全凸选择）**：`ΔV` 必须为去料（加料/零变化 → `Err`，A03 的
     `+46.28`/`+9.03` 捕获点）；量级对照逐边闭式截面公式积分
     `E = Σ L·r²(cot(θ/2)−(π−θ)/2)`（倒角 `Σ L·d²·sinθ/2`），接受带：解析 faceted 圆角
     **[0.9, 3]×E**（解析引擎只切平面-平面边，期望值只按这些边校准；2 弦近似只会多切，实测
     1.05–2.26×），OCCT 真 rolling ball **[0.5, 3]×E**（防御性兜底；可行性由上面的几何判定承重），
     倒角 **[0.5, 3]×E**（方向由符号判定承重）。R40 的 0.66× 在解析下低于 0.9 下限（双保险）。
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
   `measured_blend_radii_mm` / `blend_radius_is_analytic` / `kernel_reported_degradation`。
   缓存命中会重放该报告。产品调用点不再丢弃测量结果（审查指出的 1552/1562 静默放行在库层可见）。
5. **API（纯增量）**：`verify_bevel_result`、`FeatureInvariantReport`（+2 字段）、`VolumeBoundsMm3`、
   `INVARIANT_{ANALYTIC,OCCT}_REL_TOL`、`EvaluationReport::feature_invariants`、
   `CachedStepEntry::invariant_report`。既有 trait / 契约零改动。
6. **既有测试期望值更新（D-027 追认）**：两处把"静默自愈后仍报成功"当能力钉的测试改为
   "显式拒绝 + 可诊断错误"；自愈循环机制在 mcp 测试用**合成且可执行的** warning 继续覆盖
   （patch 1 次、`patched_source` 半径变 2.000mm、重算后无 warning），ledger/case_change_record 已记。

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `R40_fillet_is_error_not_silent_shrink` 绿 | 基线：`Ok`，体积 **191,313.377263**（−52.17%）；修复后：`Err: requested fillet 40.000 mm cannot be built ... edge 1 meets face 4 along 50.000 mm of perpendicular face width and the face carries 4 selected edge(s), so the feature needs 80.000 mm ... (WP-S4, S09)`（另有体积下限 0.66×<0.9× 双保险）。R20 立方：`Err`（方向相关 2×接触 40>10，且自愈半径 9.6≠20）；同体合法 R2/R6/R10/R20 仍 `Ok` 且实测半径=请求 | `cargo test -j 1 -p aether-lang --test wp_s4_invariants` | 通过 |
| 2 | `chamfer_volume_change_sign_is_correct` 绿 | 基线最小复现 ΔV **+9.034315**、s02_bracket **+46.282602**；修复后 `Err: ... may only remove material ... gained 46.282602 ... (A03)`；无孔对照 `Ok` 且 ΔV=−200.000000（闭式） | 同上 | 通过 |
| 3 | `invariant_does_not_kill_concave_fillet` 绿 | 凹选择+合法 gain **+42.920367**：`Ok`、体积界不施加、reason 含 F07；凸选择等量加料被 `Err`；occt 端到端 L 形凹 R2 `Ok` gain=50*(4−π)；审查延伸：10 mm 厚 L 形凹 R6 `Ok` gain=**+77.256661** | 同上 + `--features occt` | 通过 |
| 4 | 审查三个回归（旧检查红，新产品绿） | 旧检查（077d870）实测：竖边 R12 `Err "needs 24.000"`；链式 `Err "blend radius 6 ≠ 2"`；OCCT 凹 R6 `Err "needs 12.000"`（原始输出 `raw/review2_regressions_red_{default,occt}.txt`）。新产品：`legit_vertical_edge_fillet_not_rejected` / `chained_fillet_different_radii_ok` / `concave_fillet_on_L_shape_occt_ok` 全绿；另 `degraded_success_skips_magnitude_bound_but_keeps_sign` 覆盖 D-024 | 见 §3 | 通过 |
| 5 | proven-red（原始三条） | 基线 92af7b5：R40/chamfer 运行期 FAILED；凹圆角条编译期 FAILED（无 `verify_bevel_result`）。原始输出 `raw/proven_red_*.txt` | 见 §3 | 通过 |
| 6 | `cargo test -j 1 -p aether-kernel -p aether-lang` 全绿 | **33 个 test target 全 ok、0 failed**（最终合并树） | `raw/after_fix_kernel_lang.txt` | 通过 |
| 7 | 既有测试一个不少（默认套件） | **84 个 test target 全 ok、0 failed**（`--no-fail-fast`，最终合并树）；0 删除/0 skip/0 放宽；仅 D-027 追认的 2 处期望值更新 | `raw/after_fix_workspace_default.txt` | 通过 |
| 8 | occt 套件 + occt 不变量 | `--test-threads=1`：**57 个 test target 全 ok、0 failed**；`--features occt --test wp_s4_invariants` **8 passed**。注意：Lead 门禁命令原样（并行 test 线程）在本机连续 3 次在 `aether-kernel --test auto_kernel` 二进制上 `STATUS_HEAP_CORRUPTION` 崩溃（既有 OCCT 线程安全抖动，WP-S2 REPORT §5-4 已记录并建议 occt 门用 `--test-threads=1`；standalone 该二进制 15/15 通过，与本 WP 改动无关，证据 `raw/after_fix_occt_gate_exact_flake.txt` / `raw/occt_auto_kernel_standalone_green.txt` / `raw/after_fix_occt_gate_serial.txt`） | `raw/after_fix_occt_gate_serial.txt`、`raw/occt_invariants.txt` | 通过（需串行参数） |
| 9 | fmt / clippy | `cargo fmt --all -- --check` rc=0；`cargo clippy -j 1 --workspace --all-targets -- -D warnings` **rc=0** | `raw/fmt_check.txt`、`raw/clippy_workspace.txt` | 通过 |

### 2.1 审查三项阻塞的闭环

| 审查项 | 旧实现症状（077d870） | 修法 | 新产品实测 |
|---|---|---|---|
| B1 方向无关上界误杀 | 400×300×20 竖边 R12 → `Err "face 3 is only 20.000 mm across ... needs 24.000"` | 删除 bbox 最小边长启发式；改为沿 `t×n` 的垂直面宽 + `setback = r/tan(θ_int/2)`；仅全凸 | `Ok`，4 个 blend 半径全 = 12，ΔV<0，报告 `volume_bounds` 有值 |
| B2 链式 tag 冲突 | `fillet(top,6) |> fillet(bottom,2)` → `Err "blend radius is 6 ... requested 2"` | 只按本步新增面（base 圆柱半径多重集配平）；报告按步一份 | `Ok`，步 1 半径 {6}、步 2 新增半径含 {2} |
| B3(F07) 凹选择套凸模型 | OCCT L 形 10 mm 厚凹 R6 → `Err "needs 12.000"` | 凹/混合选择完全关闭可容纳性+体积判定；只做半径/拓扑 | `Ok`，gain=+77.256661（=10·36·(1−π/4)） |

### 2.2 fixed / resolved / not_covered

- **fixed = 2**：S09（圆角必须等于请求值，否则 Err：R40/R20/静默自愈三例）与 A03（去料方向/量级，
  +46.28/+9.03）；另 15A F07 回归保护（含审查延伸的凹 R6 场景）与 D-024 降级成功不误杀为防回归固定。
- **resolved = 2**：上述两条 audited 错误输入在默认构建与 occt 构建上都从"静默成功"变成显式 `Err`。
  按 **D-023**：register S09 在产品层保持 open（快照丢弃 warning 的接线在 K5 前未完成），本报告不宣称
  "S09 已整体修好"，只宣称"被审计的三个静默错误在求值器层被拒绝"。
- **not_covered = 3**：(a) D15.2 analytic 自愈内核通道保留（kernel 测试覆盖），产品级圆角自愈循环
  仍不可达——自愈目标半径 0.98×face_span 大于几何可行上界（D-027 已记账，需 K4/K5 复核）；
  (b) 被拒特征已分配的 kernel handle 不释放（trait 无 release 语义，低危，同审查 ⑦）；
  (c) 体积量级是校准带而非逐位等价（见 §5-3），逐位体积等价不在本承诺内。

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
| `crates/aether-lang/src/evaluator.rs` | 不变量层 + 方向相关可容纳性 + 每步报告接线 | WP-S4 主体 |
| `crates/aether-lang/tests/wp_s4_invariants.rs` | 新增 6 条默认 + 2 条 occt（含审查三回归、D-024 降级、报告可见性断言） | 判据 + 审查回归 |
| `crates/aether-app/tests/golden_cad_benchmarks.rs` | `gold_04` 期望值更新（D-027 追认） | 旧断言把 S09 静默自愈当能力；改为显式拒绝 |
| `crates/aether-mcp/src/server.rs` | `test_ai_mistake_noop_boolean_and_auto_heal` 期望值更新 + `patched_source` 断言 + 合成 warning 措辞订正（D-027 追认） | 同上；审查 M3 的过度声明已闭环 |
| `docs/evidence/waves/WP-S4/**` | REPORT/proven_red/gate_s_cases/raw/REVIEW.md（审查报告入仓） | 四件套证据 |
| `docs/evidence/gate_s/case_change_records/WP-S4.json` | 新增 | Gate-S 用例/断言变更台账（不改 `tools/gate_s/**`） |
| `docs/evidence/baseline_changes/ledger.jsonl` | 2 行（D-027） | 既有期望值变更记账（审查 M3 措辞已订正） |

- **没碰契约**：`aether-contracts`、`T15.0b_contract.md` 零改动；未改 `crates/aether-kernel*/**`、未改 `tools/gate_s/**`。
- **既有测试**：0 删除、0 skip/ignore、0 容差放宽；2 处期望值按 D-027 更新（加强：显式拒绝 + 可诊断原因）。
- **合并**：`git merge master` 三次：`fe48a35`(d824594)、`e306129`(cd6b88f)、`20354e0`(7401e33)。
  冲突处理：ledger 双方追加（两侧保留 + 逐行 JSON 校验）；其余自动合并。
- **Gate-S（推理，未修改 Gate-S）**：`C-SILENT-fillet_too_big`（must_fail，R20）错误文本变为方向相关
  接触判定 → 仍 PASS(required_rejection)；`C-AUDIT-S12-health-r40` 求值阶段即被拒 → LIE→REFUSED；
  `C-AUDIT-A03-chamfer-upper-bound` 仍 REFUSED（理由改为 A03 方向）；正例 `B-C-fillet-default/occt`、
  `C-LEAD-1/2/3` 不变；`lie_count` 只降不升。新增 6 条草案见 `gate_s_cases.json`（含 3 条审查回归）。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **D-023 口径**：register S09 在产品层保持 open（快照仍不带 degraded/warning 的接线属 K5）；本 WP
   只保证"被审计的静默错误变成显式 `Err`"，不宣称产品层 S09 全修。
2. **D-024 部分成功（success+warning）与可容纳性判定的张力**：产品路径上 `AutoKernel` 目前**丢弃**
   OCCT 的部分成功 warning（D-023 记账的同一缺口），求值器因此看不到"部分施加"；一个
   "2×setback > 垂直面宽"的凸选择现在会被方向相关判定直接 `Err`（而不是渲染部分成功）。
   直接 kernel 调用与 `verify_bevel_result(..., degraded=true)` 已支持放行（单测覆盖）；若产品要暴露
   "部分成功"，需要 K5 把 warning 接到快照/求值器（本层已预留 `kernel_reported_degradation` 通道）。
   **需要 Lead 决策**：是否接受"产品层对部分可行圆角选择直接拒绝"这一当前行为（D-024 允许部分成功，
   但产品无通道时拒绝是唯一诚实选择）。
3. **体积量级是校准带而非逐位等价**：解析 [0.9,3]× 闭式（只校准平面-平面边）、OCCT [0.5,3]×、
   倒角 [0.5,3]×。R40 由方向相关判定 + 0.9 下限双保险；部分施加（无 warning 时）理论上可能落在带外，
   属残余风险（见 2）。
4. **覆盖缺口显式记录**：selector/edge/face metadata 不可用、无新增 blend 圆柱、闭式期望不可校准、
   凹/混合选择等情形都**记录**在 `coverage_notes` / `volume_check_disabled_reason` 并随
   `EvaluationReport` 到达调用方，不伪造判决；但产品 HTTP/MCP 响应尚未把该字段序列化出去（属 K5/S12 接线）。
5. **被拒特征 handle 不释放**（审查 ⑦，低危，trait 无 release 语义）。
6. **A01 回归**：A01 由 WP-S5 修复，其 `draft_1p5_measured_1p5` / `draft_2_measured_2` 在
   `-p aether-kernel` 套件中继续全绿（本 WP 未新增 draft 不变量）。
7. **【既有门禁抖动，非本 WP 引入】OCCT 并行测试堆崩溃**：`cargo test -j 1 -p aether-app -p aether-kernel
   -p aether-kernel-occt --features occt --no-fail-fast`（默认并行 test 线程）在本机连续 3 次于
   `aether-kernel --test auto_kernel` 进程出现 `STATUS_HEAP_CORRUPTION`（0xc0000374）；同一二进制
   standalone 15/15 通过，同一命令加 `--test-threads=1` 全 57 target 绿。该抖动在 WP-S2 REPORT §5-4 已有记录
   （OCCT/cadrum 线程安全），与本 WP 改动无关。**建议 Lead 的 occt 门固定 `--test-threads=1`。**
