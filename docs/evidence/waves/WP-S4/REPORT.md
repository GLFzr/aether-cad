# WP-S4 报告 — 几何不变量（S09 / A01 / A03）

> 交付四件套：代码 + 测试（`crates/aether-lang/tests/wp_s4_invariants.rs`，3 条默认 + 1 条 occt）、
> `proven_red.json`（基线 92af7b5 红→绿）、Gate-S 用例草案 `gate_s_cases.json` + `case_change_records/WP-S4.json`、本报告。

## 1. 做了什么（逐条对应 §4.2 WP-S4 动作）

1. **把不变量层放进求值器**（`crates/aether-lang/src/evaluator.rs`，新增约 460 行，`verify_bevel_result`）。
   层的位置是硬约束：树里唯一的特征结果不变量在 `aether-kernel-occt/src/features.rs`，整 crate 由
   `cfg(feature = "occt")` 守护（契约 D14），**默认构建一条不变量都没有**——R40 的 −52.2%、
   R20 的 −88%、倒角 +46 mm³ 都是在默认产品路径上"成功"的。求值器是唯一同时看得到**请求值**与
   **各后端实测结果**、且两条构建都必经的层（`execute_call_on_kernel` 的 `fillet`/`chamfer` 分支）。
2. **上下界双检（请求值 vs 实测变化量）**。成功返回后测量结果，三类检查：
   - **请求可容纳性（上界/可行性）**：rolling-ball 圆角/倒角在相邻面上各占 `x mm` 的切点接触；
     同一面上有 ≥2 条选中边时要求 `2x ≤ 面净跨度`，只有 1 条时要求 `x ≤ 面净跨度`（面跨度 =
     face_metadata bbox 最小非零边长，与解析侧既有 bbox 启发式同口径）。不满足 → `Err`（R40/R20 的
     捕获点）。
   - **实测圆角半径 == 请求半径**（圆角）：解析面按 `provenance_feature == tag` 取 blend 面注解半径
     （容差 **1e-9** 相对），OCCT 面按"输入上不存在的圆柱半径"取新 blend 面半径（容差 **1e-6** 相对）；
     任一实测半径 ≠ 请求 → `Err`（R6→R0.49 / R20→R9.6 的捕获点）。
   - **体积方向 + 量级（仅可证明全凸时）**：`ΔV` 必须为去料（凸选择上加料/零变化 → `Err`，A03 的
     捕获点）；量级必须在闭式截面公式积分的 `[0.5, 3]` 倍内：
     圆角 `L·r²(cot(θ/2) − (π−θ)/2)`、倒角 `L·d²·sin(θ)/2`，θ 由契约的外二面角取 `360° − dihedral`。
3. **只有可证明全凸才启用体积不变量（15A F07 教训）**：凸凹标签复用 WP-S3 修好后的
   `edge_metadata.convexity`；任何凹边/`SmoothTangent`/不可判边都把体积检查关掉，并在
   `FeatureInvariantReport.volume_check_disabled_reason` 里写明"不是全凸、F07 保护、凹圆角合法加料"。
   合法凹圆角（`gain = L·r²(1−π/4) = 42.920367`）因此不被误杀；同一份检查器对**凸选择**上同样
   "+42.92" 的加料结果必须报 `Err`（激活对照，见测试 `invariant_does_not_kill_concave_fillet`）。
4. **不静默跳过（可审计覆盖）**：每次检查把"哪些检查真的执行了/为什么禁用"记进
   `FeatureInvariantReport.coverage_notes`；后端无法描述自身（selector/edge/face metadata 失败、
   id 空间对不上）时不做假判决，而是明确记录并放行（不引入误杀）。
5. **API 面（纯增量）**：`pub fn verify_bevel_result`、`pub struct FeatureInvariantReport`、
   `pub struct VolumeBoundsMm3`、`pub const INVARIANT_{ANALYTIC,OCCT}_REL_TOL`。既有 trait / 契约零改动。
6. **既有测试的期望值更新（见 §4）**：两条测试把"静默自愈后仍报成功"当成能力来钉，按 WP-S4 语义改为
   "显式拒绝 + 自愈循环机制用可执行合成 warning 覆盖"。

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `R40_fillet_is_error_not_silent_shrink` 绿 | 基线：`Ok`，体积 **191,313.3772625807**（−52.17%，watertight=true，无 warning）；修复后：`Err: fillet: requested fillet 40.000 mm cannot be built ... face 2 is only 50.000 mm across and carries 4 selected edge(s) ... needs 80.000 mm` | `cargo test -j 1 -p aether-lang --test wp_s4_invariants` | 通过 |
| 2 | `chamfer_volume_change_sign_is_correct` 绿 | 基线（最小复现，200×150×25 板 + 2×Ø36 孔，2mm 倒角）：`Ok`，ΔV **+9.034315 mm³**；s02_bracket 模型基线 ΔV **+46.282602 mm³**。修复后：`Err: chamfer: a chamfer of convex edges may only remove material, but the result gained ... (register A03)`；无孔对照仍 `Ok` 且 ΔV = −200.000000（闭式） | 同上 | 通过 |
| 3 | `invariant_does_not_kill_concave_fillet` 绿 | 凹选择 + 审计合法 gain **+42.920367320510 mm³**：检查器 `Ok`、`all_selected_edges_convex=false`、`volume_bounds=None`、禁用原因含 F07；同量加料的**凸**选择被 `Err`（激活对照）；真实 R2 凸圆角 `Ok` 且 volume bounds 生效。occt 端到端（`--features occt`）：L 形件凹圆角 R2 `Ok`，gain=+42.920367（见 §2.1） | 同上 + `--features occt` | 通过 |
| 4 | 三条都有 proven-red（基线 master 红） | 基线 92af7b5：行为两条运行期 FAILED（见 §3），F07 保护条编译期 FAILED（`unresolved import aether_lang::evaluator::verify_bevel_result`，即不变量层不存在） | `docs/evidence/waves/WP-S4/raw/proven_red_*.txt` | 通过 |
| 5 | `cargo test -j 1 -p aether-kernel -p aether-lang` 全绿 | **28 个 test target 全 `ok`、0 failed**（合并后重跑，含新增 3 条） | 见 `raw/after_fix_kernel_lang.txt` | 通过 |
| 6 | 既有测试一个不少（默认套件） | `cargo test -j 1 --workspace --no-fail-fast`：**76 个 test target 全 ok、0 failed**（合并 master fe48a35 后重跑）；未删除/跳过/放宽任何测试（2 处期望值更新见 §4） | 见 `raw/after_fix_workspace_default.txt` | 通过 |
| 7 | `cargo fmt --all -- --check` | rc=0（合并树） | `raw/fmt_check.txt` | 通过 |
| 8 | workspace clippy（`-D warnings`） | **外部红**：`crates/aether-mcp/src/tools.rs:3099`（master WP-S12 2c8b681 的 `manual_is_multiple_of`）；本 WP 改动隔离验证全绿（aether-lang / aether-app `--all-targets` rc=0；aether-mcp 在豁免该 master lint 后 rc=0） | `raw/clippy_workspace_external_failure.txt`、`raw/clippy_app.txt`、`raw/clippy_mcp_with_master_lint_allowed.txt` | 部分（非本 WP 引入，见 §5-6） |

### 2.1 occt 构建（同一求值器层在 OCCT 后端的验证）

- `cargo test -j 1 -p aether-lang --features occt --test wp_s4_invariants`：
  `4 passed; 0 failed`，含 `invariant_does_not_kill_concave_fillet_occt_end_to_end`（AutoKernel 产品路径上
  的**真实凹 rolling-ball 圆角**：L 形件、`edges(concave && parallel(+Z))`、R2，实测 `gain = 50*(4−π)
  = 42.920367...`，容差 1e-6 相对；不变量层接受）与另外 3 条默认判据（同一测试二进制）。
- 合并 master fe48a35 后重跑：`cargo test -j 1 -p aether-lang --features occt --test wp_s4_invariants`
  → **4 passed; 0 failed**（`raw/occt_invariants.txt`）。
- Lead 门禁命令 `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt --no-fail-fast`：
  **合并树 52 个 test target 全 ok、0 failed**（`raw/after_fix_occt_gate.txt`）。

### 2.2 fixed / resolved / not_covered

- **fixed = 2**：S09（圆角必须等于请求值，否则 Err，含 R40/R20/静默自愈三例）与 A03（去料特征方向/量级，
  含 +46.28/+9.03 两例）；另有 15A F07 回归保护条（不变量只在可证明全凸时启用）作为防回归固定。
- **resolved = 2**：上述两条的 audited 错误输入（R40、R20、brexam 倒角）在默认构建与 occt 构建上
  都从"静默成功"变成显式 `Err`（Gate-S 侧表现为 LIE→PASS(required_rejection)/REFUSED，见 §4）。
- **not_covered = 1**：(a) D15.2 的 analytic 自愈**内核通道**保留（kernel/AutoKernel 层有测试），只是
  DSL/HTTP/MCP 产品路径不再把它当成功——自愈目标半径本身的估计仍偏大（属 WP-K4）；
  (b) "圆柱边倒角少切 36.8" 这一 sub-case 已由 WP-S2 的 >12 边显式拒绝覆盖，不是本 WP 的不变量抓到的；
  (c) 体积量级是宽包络而非逐位等价（见 §5-3），逐位体积等价不在本 WP 承诺内。

## 3. proven-red（基线 `92af7b5b0add84269c9bec23d3a12bd7353e6ac6`）

| 用例 | 基线结果 | 退出码 | 基线证据摘要 |
|---|---|---|---|
| `R40_fillet_is_error_not_silent_shrink` | **运行期 FAILED** | 101 | 2 snapshots，终体积 `191313.3772625807`（板 400,000 的 −52.17%），watertight=true，healing_warning=None；断言"必须显式错误"红 |
| `chamfer_volume_change_sign_is_correct` | **运行期 FAILED** | 101 | 6 snapshots，终体积 `699115.2333269655`（输入 `699106.199012`，**+9.034315**）；s02_bracket 全模型基线 `+46.282602`（`raw/baseline_s02_chamfer_plus46.txt`） |
| `invariant_does_not_kill_concave_fillet` | **编译期 FAILED** | 101 | `error[E0432]: unresolved import aether_lang::evaluator::verify_bevel_result` —— 基线不存在不变量层，F07 保护无从谈起（与 WP-S2 的 D17 通道同一举证方式）；修复后由默认构建的"决策记录 + 凸/凹双向对照"与 occt 端到端共同证明 |

基线记录方式：`.worktrees/WP-S4-red`（detached 92af7b5）只拷入新测试文件，产品代码零改动；
行为两条用去掉新 API 引用的测试副本取得运行期红，全量文件取得编译期红（两份原始输出在 `raw/`）。

## 4. 影响面

改动文件：

| 文件 | 改动 | 理由 |
|---|---|---|
| `crates/aether-lang/src/evaluator.rs` | +约 460 行：不变量层 + `fillet`/`chamfer` 分支调用 | WP-S4 主体；`fillet/chamfer` 成功返回后必须通过实测校验 |
| `crates/aether-lang/tests/wp_s4_invariants.rs` | 新增（3 默认 + 1 `cfg(feature="occt")`） | 三条判据 + F07 双向对照 |
| `crates/aether-app/tests/golden_cad_benchmarks.rs` | `gold_04_ai_spatial_mistake_and_self_healing_loop` 期望值更新 | 旧断言把"S09 静默自愈成功 + WARN_FILLET_DEGRADED"当作能力；现语义是显式拒绝。**断言加强**（从"有 warning"到"必须被拒绝且错误可诊断"），测试名保留 |
| `crates/aether-mcp/src/server.rs` | `test_ai_mistake_noop_boolean_and_auto_heal` 期望值更新 | 同上（R12 on 6mm 板）；自愈循环改用**可合法执行的合成 warning（12→2.0）**继续覆盖机制：patch 1 条、重算后无 warning。测试名保留 |
| `docs/evidence/waves/WP-S4/**` | 新增 | 四件套证据 |
| `docs/evidence/gate_s/case_change_records/WP-S4.json` | 新增 | Gate-S 用例/既有断言变更台账（不修改 `tools/gate_s/**`） |
| `docs/evidence/baseline_changes/ledger.jsonl` | 追加 2 行 | 两处既有测试期望值变更的 ledger 记录（见上） |

- **合并**：`git merge master` → `fe48a35`（WP-S7/WP-S12 已并入），合并冲突仅
  `docs/evidence/baseline_changes/ledger.jsonl`（双方都追加行），按"两侧全保留 + 逐行 JSON 校验"解决；
  `crates/aether-mcp/src/server.rs` 的 WP-S12 IGES 断言与 WP-S4 自愈循环断言位于不同测试区，自动合并。
  合并后重跑默认套件 / occt 套件 / clippy（见 §2）。
- **没碰契约**：`aether-contracts`、`T15.0b_contract.md` 零改动。
- **既有测试**：0 删除、0 skip/ignore、0 容差放宽；2 处期望值按新语义更新（加强），已在
  `REPORT` 本节 + `case_change_records/WP-S4.json` + `baseline_changes/ledger.jsonl` 三处登记。
- **写范围说明**：两处既有测试（`aether-app` / `aether-mcp`）不在 §4.2 WP-S4 列的 scope 内，
  但完成判据明确"必须改期望值时走 ledger + REPORT §4"，且这是 R40/R20 必须 Err 的直接后果；
  与 D-022（WP-S12 既有断言更新被 Lead 追认）同类，**已在 §5 列为需要 Lead 追认的点**。
- **Gate-S 影响（推理，未修改 Gate-S）**：既有用例 `C-SILENT-fillet_too_big`（R20 cube，must_fail）
  应从 LIE → PASS(required_rejection)；`C-AUDIT-S12-health-r40`（先求值 R40 再审计）从 LIE →
  REFUSED（因为 R40 在求值阶段就被拒）；`C-AUDIT-A03-chamfer-upper-bound` 从 REFUSED → REFUSED
  （拒绝理由变为 WP-S4 方向不变量）；正例 `B-C-fillet-default/occt`、`C-LEAD-1/2/3` 不变。
  `lie_count` 只会下降（0 个既有正例被新拒绝逻辑翻成 REFUSED 以外的状态）。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **【需要 Lead 追认写范围】** 两处既有测试的期望值更新在 `crates/aether-app/tests/golden_cad_benchmarks.rs`
   与 `crates/aether-mcp/src/server.rs`（不在 WP-S4 列出的 scope）。不更新则 R40/R20 判据无法同时成立
   （两测试断言的正是"S09 静默自愈成功"）。请按 D-022 先例追认；ledger/case_change_record 已备。
2. **【产品行为变化，需要 Lead 知情】** 求值器层现在拒绝"任何实测半径 ≠ 请求半径"的成功结果，因此
   15A 的 analytic 自愈通道（D15.2，kernel/AutoKernel 层仍存在并被 kernel 测试覆盖）在 DSL/HTTP/MCP
   产品路径上不再表现为"成功 + warning"，而是显式 `Err`。这正是 S09 要求（"R6→R0.49 仍成功"是缺陷），
   但意味着产品级 `aether_trigger_self_healing_loop` 对圆角降级**实际上不会再被触发**——因为
   analytic 自愈目标半径（`0.98 × face_span`）本身仍大于几何可行上界（对面内两条选中边要求
   `2r ≤ span`）。自愈估计的修正属 **WP-K4**（OCCT 逐边可行性预检）；本 WP 只做诚实拒绝。
3. **体积量级界不是严格等价断言**：`[0.5, 3] × 闭式` 是一个**宽**包络（解析 2 弦面片近似会多切
   ~1.36 倍/单边，25mm 半径极限件实测 2.26 倍；真实 OCCT rolling ball ≈0.96 倍）。因此它抓的是
   "方向反了/量级错一个数量级/没切"，而**不是**"与闭式解逐位相等"。逐位相等只对**半径**与**桶形件
   体积**可行（半径检查是 1e-9/1e-6）。若 Lead 要求更紧的体积等价，需要把每边的真实截面几何
   （相邻面夹角、端点过渡、多边公共顶点叠切）算进去，属后续 WP-S8/WP-K4 量级的工作。
4. **覆盖缺口（显式记录，不伪造判决）**：后端拿不到 selector/edge/face metadata（或 id 空间不一致）、
   结果没有可测 blend 圆柱（torus/自由曲面 blend）、非全凸选择时，相应检查被**记录为跳过**而不是
   通过（`FeatureInvariantReport.coverage_notes` / `volume_check_disabled_reason`）；此时只有其余
   可测量的检查生效。
5. **A01 回归**：A01（拔模 √2）由 WP-S5 修复，其 `draft_1p5_measured_1p5` / `draft_2_measured_2`
   在本 WP 的 `-p aether-kernel` 套件中继续全绿（未新增 draft 不变量：本 WP 动作只要求去料特征；
   draft 的"请求值=实测值"由 WP-S5 的闭式解测试钉住）。
6. **【外部阻塞，非本 WP 引入】workspace clippy 在合并树上红**：`cargo clippy -j 1 --workspace --all-targets -- -D warnings`
   在 `crates/aether-mcp/src/tools.rs:3099`（`de_lines.len() % 2 != 0` → `manual_is_multiple_of`）失败；
   该行由 **master 的 WP-S12 提交 2c8b681** 引入，本 WP 未改 `tools.rs`。证据与隔离：
   `raw/clippy_workspace_external_failure.txt`（含失败行 blame）、`raw/clippy_app.txt`（`-p aether-app --all-targets`
   rc=0）、`raw/clippy_mcp_with_master_lint_allowed.txt`（加 `-A clippy::manual_is_multiple_of` 后 aether-mcp 全绿，
   证明 WP-S4 改动本身 clippy-clean）。`cargo fmt --all -- --check` rc=0（`raw/fmt_check.txt`）。
