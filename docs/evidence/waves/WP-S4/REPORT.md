# WP-S4 报告 — 几何不变量（S09 / A01 / A03）

> 交付四件套：代码 + 测试（`crates/aether-lang/tests/wp_s4_invariants.rs`，10 条默认 + 2 条 occt）、
> `proven_red.json`（基线 92af7b5 红→绿 + 审查回归在 077d870 上红→绿）、Gate-S 用例草案
> `gate_s_cases.json` + `case_change_records/WP-S4{,-002,-003}.json`、本报告（含两轮独立审查的闭环）。
>
> **修订史（四轮）**：① 基线不变量层（实测半径 + 体积带 + F07 保护）；② 审查返工（方向相关面宽、
> 链式 tag、凹选择、bbox 规则）；③ 修正预构建接触模型对孔缘**弦段**的误杀（收窄到解析引擎实际会切的
> 直线平面-平面棱边）——但该轮把模型降级为 WARN、并把体积带下限全局调到 0.8，属**错误方向**；
> ④ **终版**（本报告主体）：收窄模型**恢复硬 Err**；体积带**资格化**（不再调数值）；新增**结构
> B-Rep 证据**（输入极端平面不得脱离包围盒）替代全局 band 的承重。纠错论证见 **§4.1**。

## 1. 做了什么（逐条对应 §4.2 WP-S4 动作 + 两轮审查返工）

1. **不变量层放在求值器**（`crates/aether-lang/src/evaluator.rs`，`verify_bevel_result`）。层的位置是
   硬约束：树里唯一的特征结果不变量在 `aether-kernel-occt/src/features.rs`，整 crate 由
   `cfg(feature = "occt")` 守护（契约 D14），**默认构建一条不变量都没有**——R40 的 −52.2%、R20 的
   −88%、倒角 +46 mm³ 都是在默认产品路径上"成功"的。求值器是唯一同时看得到**请求值**与**后端实测
   结果**、且两条构建都必经的层。
2. **四条证据链（终版）**。`Ok` 之后测量结果：
   - **预构建切点接触门（硬 Err，仅直线平面-平面棱边）**：rolling-ball 圆角/倒角在相邻面上各占
     `setback` 的切点接触（`setback = r/tan(θ_int/2)`，90° 角处 = r；倒角 = d）；同一平面面上
     **平行对边**要求两端接触之和 ≤ 两边线在**面平面内**的切线距离（用面内边线距，不用轴对齐 bbox，
     斜面/棱柱不再误杀）。门只对 `is_straight_planar_edge`（与解析 bevel 引擎
     `healing.rs::is_planar_planar` 一致）取判决：R40（50 mm 侧面两条平行边线仅 50 mm < 80 mm）与
     R26/R28/R30/R32/R35 在这里被拒。**弦边/曲面边不参与**——圆孔缘在 B-rep 里是弦链，弦中点切线
     可以"平行且相距小于接触宽"而真实环形接触带互不相交（第三轮误杀的根因，见 §4.1）。
   - **实测新 blend 半径 == 请求半径（fillet）**：只把**本次特征新增**的 blend 面作为证据——输入的
     圆柱半径与结果按多重集一对一配平，剩余即新增面；解析面按 `provenance_feature == tag` 取注解
     半径（容差 **1e-9** 相对），OCCT 按"新增圆柱半径"（**1e-6** 相对）。链式
     `fillet(top,6) |> fillet(bottom,2)` 按步核对，不会拿上一步的 6 mm 面比 2 mm 请求。
     R20 立方（自愈到 R9.6）由本检查拒绝（10 mm 立方同时也会被接触门拒：2r=40 > 10）。
   - **体积方向 + 资格化量级带（仅可证明全凸选择）**：`ΔV` 必须为去料（加料/零变化 → `Err`，
     A03 的 `+46.28`/`+9.03` 捕获点）。量级带对照逐边闭式 `E = Σ L·r²(cot(θ/2)−(π−θ)/2)`（倒角
     `Σ L·d²·sinθ/2`），**只在资格条件全部满足时启用**（§4.1）：(a) 全凸；(b) 选中边两两不共享
     角点（无 contact overlap）；(c) 解析闭式适用（选中边全为直线平面-平面、输入无自由曲面，
     仅平面/圆柱）；(d) fillet 的实测半径恒等可执行。不满足资格 → **不做量级判定**，报告写
     `band:not_applicable(<原因>)`，判据只留半径/方向/结构/拓扑。带下限保持 **0.8×**（**未**再调
     数值；终版把它从"全局承重"降级为"资格内大损失兜底"）。
   - **结构 B-Rep 证据：输入极端平面不得脱离包围盒（新，替代全局 band 的承重）**：切点式去料特征
     只修剪它接触的面、不能把实体从该面所在平面"剥离"。因此对每个方向：若**输入**有平面面位于输入
     包围盒极端（法向平行该轴且平面坐标 = bbox 极值），则**结果**包围盒必须仍达到同一坐标。R40 的
     结果 bbox 在 y 方向由 `0..80` 缩到 `6.213..73.787`（内缩 **6.213 mm**，虽然板有 y=0 与 y=80 两个
     平面面）→ `Err`；而合法的近半跨圆角 `box(10,10,10) R4.9` bbox 逐位保持。该证据与去除率尺度
     无关，是终版替代全局 band 的结构拒绝（R26/R28/R30/R32/R35 除接触门外也全部命中此条）。
   - **降级成功（D-024）不误杀**：内核自己报告"部分施加/降级"（`success + warning`，contract
     D17/D-024）时，量级界不可校准 → 关闭量级、保留方向/半径/结构，并把原因写进报告；单测
     `degraded_success_skips_magnitude_bound_but_keeps_sign` 双向证明（未降级 → 量级 Err；降级 → Ok
     且方向仍生效）。
3. **F07 保护（15A 教训，含审查延伸场景）**：任何凹边/`SmoothTangent`/不可判边都关闭**接触门与
   体积/结构判定**（不是"用凸角模型套凹角"），只保留可测量的 blend 半径与拓扑判定。合法凹圆角因此
   不被误杀：默认构建决策记录（gain +42.920367）与 occt 端到端（面宽 50 的 L 形 +42.92、审查场景
   10 mm 厚 L 形 R6 = **+77.256661** 均接受）；同一检查器对凸选择上的等量加料仍报 `Err`（激活对照）。
4. **覆盖可见（审查 M1）**：`EvaluationReport` 新增 `feature_invariants: Vec<FeatureInvariantReport>`，
   每个 fillet/chamfer 步一份；报告含 `coverage_notes` / `volume_check_disabled_reason`
   （`band:not_applicable(...)` 在此如实记录）/ `measured_blend_radii_mm` / `blend_radius_is_analytic` /
   `kernel_reported_degradation` / `volume_bounds_mm3`。缓存命中会重放该报告。产品调用点不再丢弃
   测量结果（审查指出的 1552/1562 静默放行在库层可见）。
5. **API（纯增量）**：`verify_bevel_result`、`FeatureInvariantReport`、`VolumeBoundsMm3`、
   `INVARIANT_{ANALYTIC,OCCT}_REL_TOL`、`EvaluationReport::feature_invariants`、
   `CachedStepEntry::invariant_report`。既有 trait / 契约零改动；终版删除了第三轮临时加的
   `FeatureInvariantReport::warnings`（判决恢复硬 Err 后无生产者，避免"零测试、零产品可见"的死字段）。
6. **测试期望值更新（D-027 追认 + 第三/四轮 D-024 语义变更）**：两处把"静默自愈后仍报成功"当能力钉的
   测试改为"显式拒绝 + 可诊断错误"；自愈循环机制在 mcp 测试用**合成且可执行的** warning 继续覆盖
   （patch 1 次、`patched_source` 半径变 2.000mm、重算后无 warning）。第四轮：
   `R40/R20` 断言改为点名**接触门/实测**证据；12 边全选夹具的 `volume_bounds` 断言改为
   `band:not_applicable`（带只在资格内启用）；`gold_04` 与 WP-S9 两处接受"显式拒绝"的既有诚实形态。
   全部记录在 `ledger.jsonl` + `case_change_records/WP-S4{,-002,-003}.json`。

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `R40_fillet_is_error_not_silent_shrink` 绿 | 基线：`Ok`，体积 **191,313.377263**（−52.17%）；终版：`Err: fillet: requested 40.000 mm cannot be built ... on planar face #... the two selected straight edges ... only 50.000 mm apart in the face plane ... needs 80.000 mm ... (WP-S4, S09)`（硬接触门）；结构证据独立复核：结果 bbox y 内缩 **6.213 mm** 而输入有 y=0/80 平面面。R20 立方：`Err`（接触门 2r=40 > 10 mm 面距，亦可由实测半径 9.6≠20 拒）；同体合法 R2/R6/R10/R20 仍 `Ok` 且实测半径=请求 | `cargo test -j 1 -p aether-lang --test wp_s4_invariants` | 通过 |
| 2 | `chamfer_volume_change_sign_is_correct` 绿 | 基线最小复现 ΔV **+9.034315**、s02_bracket **+46.282602**；修复后 `Err: ... may only remove material ... gained 46.282602 ... (A03)`；无孔对照 `Ok` 且 ΔV=−200.000000（闭式） | 同上 | 通过 |
| 3 | `invariant_does_not_kill_concave_fillet` 绿 | 凹选择+合法 gain **+42.920367**：`Ok`、体积/结构界不施加、reason 含 F07；凸选择等量加料被 `Err`；同体 12 边真实 R2 圆角 `Ok`（`band:not_applicable`，半径=2 实测）；occt 端到端 L 形凹 R2 `Ok` gain=50*(4−π)；10 mm 厚 L 形凹 R6 `Ok` gain=**+77.256661** | 同上 + `--features occt` | 通过 |
| 4 | 审查三个回归（旧检查红，新产品绿） | 旧检查（077d870）实测：竖边 R12 `Err "needs 24.000"`；链式 `Err "blend radius 6 ≠ 2"`；OCCT 凹 R6 `Err "needs 12.000"`（`raw/review2_regressions_red_{default,occt}.txt`）。新产品：`legit_vertical_edge_fillet_not_rejected` / `chained_fillet_different_radii_ok` / `concave_fillet_on_L_shape_occt_ok` 全绿；`degraded_success_skips_magnitude_bound_but_keeps_sign` 覆盖 D-024 | 见 §3 | 通过 |
| 5 | proven-red（原始三条） | 基线 92af7b5：R40/chamfer 运行期 FAILED；凹圆角条编译期 FAILED（无 `verify_bevel_result`，`raw/proven_red_*.txt`） | 见 §3 | 通过 |
| 6 | **B1 回归（第四轮）：合法近半跨圆角不得被体积带误杀** | `box(10,10,10) R4.9`：`Ok`，去料 **487.473679 mm³**（线性和 618.310812×**0.7884**），12 个 blend 半径全 **4.9**、watertight、bbox 逐位保持、`band:not_applicable(contact overlap)`；`box(10,10,10) R5.0`（精确半跨）`Ok` 去料 500.000000；`box(40,40,40) R19.6` `Ok` 去料 31,198.315446（0.7884×）。OCCT 权威件 `box(10) R4.9`：`Ok`，removal **460.751237**、半径全 4.9（审查实测） | `cargo test -j 1 -p aether-lang --test wp_s4_invariants legal_half_span` | 通过 |
| 7 | **B2 回归（第四轮）：收窄模型恢复硬 Err** | `box(100,80,50) R26/R28/R30/R32/R35` 全部 `Err "cannot be built ... in the face plane"`（第四轮前它们 `Ok`，ratio 0.810–0.950 且 band 不触发）；`-p aether-lang` 含两条伺服阀夹具全绿（收窄已独立修掉弦边误杀，不需要降级） | 同上 `overlapping_fillet_request` + `--lib` | 通过 |
| 8 | **结构证据回归（第四轮）** | `verify_bevel_result` 直接喂"y 向内缩 6.213 mm"的合成结果（R40 bbox 签名）→ `Err "bounding box detached from ... extreme planar face plane(s): y- 6.213203 mm ..."`（请求 2 mm 通过接触门，证明结构证据独立承重） | 同上 `structural_bbox_evidence` | 通过 |
| 9 | occt 套件 + occt 不变量 | `--test-threads=1`：**57 个 test target 全 ok、0 failed**（历史轮，见 `raw/after_fix_occt_gate_serial.txt`）；`cargo test -j 1 -p aether-lang --features occt --test wp_s4_invariants -- --test-threads=1` **12 passed**（终版含 10 条默认 + 2 条 occt-only） | `raw/round3_occt_invariants.txt`、`raw/round4_occt_invariants.txt` | 通过（需串行参数） |
| 10 | `-p aether-lang -p aether-kernel -p aether-mcp` 全绿 | 终版（`git merge master 79b76c8` 之后）：**43 个 `test result:` 全 ok、0 failed**（含 WP-D2 的 `wp_d2_*`、WP-I1 的 persistent-id 测试、WP-K5 的 degradation-wiring 测试） | `raw/round4_after_fix_workspace_default.txt` | 通过 |
| 11 | `aether-app --test golden_cad_benchmarks` | **11 passed**（`gold_04` 的 R20-8mm 被硬接触门拒，接受消息路径含 `cannot be built`） | `raw/round4_app_golden.txt` | 通过 |
| 12 | fmt / clippy | `cargo fmt --all -- --check` rc=0；`cargo clippy -j 1 --workspace --all-targets -- -D warnings` **rc=0** | `raw/round4_fmt_clippy.txt` | 通过 |
| 13 | 既有夹具（第三轮红）回归 | `rewriter::tests::test_parse_and_eval_aerospace_servo_valve` / `test_incremental_dag_cache_hit_ratio` **ok**（`-p aether-lang --lib` 11 passed） | `raw/round4_after_fix_workspace_default.txt` | 通过 |

### 2.1 审查阻塞的闭环（两轮审查）

| 审查项 | 旧实现症状 | 修法（终版） | 新产品实测 |
|---|---|---|---|
| B1 方向无关上界误杀 | 400×300×20 竖边 R12 → `Err "face 3 is only 20.000 mm across ... needs 24.000"` | 删除 bbox 最小边长；改**面内平行边线距离**；仅全凸 | `Ok`，4 个 blend 半径全 = 12，ΔV<0，band 资格内通过（ratio 1.3648） |
| B2 链式 tag 冲突 | `fillet(top,6) |> fillet(bottom,2)` → `Err "blend radius is 6 ... requested 2"` | 只按本步新增面（base 圆柱半径多重集配平）；报告按步一份 | `Ok`，步 1 半径 {6}、步 2 新增半径含 {2} |
| B3(F07) 凹选择套凸模型 | OCCT L 形 10 mm 厚凹 R6 → `Err "needs 12.000"` | 凹/混合选择完全关闭接触门+体积/结构判定；只做半径/拓扑 | `Ok`，gain=+77.256661（=10·36·(1−π/4)） |
| P1′ 斜面 bbox 误杀（WP-S9 交接） | 梯形 R51 / 菱形 R13 在旧 bbox 启发式与旧 0.9 体积下限下均被拒 | 面内边线距 + 体积带资格化（终版：其 12 边选择 `band:not_applicable`，不做全局 band） | `slanted_face_fillet_not_rejected`：两体 `Ok`、12 个 blend 半径=请求、结构证据通过（z 向 cap 面保持在原平面；x/y 向无极端平面面故不判） |
| R3 预构建模型弦边误杀（第三轮） | 伺服阀夹具底倒角选中 160 条孔缘**弦段**，#24/#179 面内线距 0.489 mm < 2×1 mm → `Err`，`rewriter` 两条既有单测红 | 模型**收窄**到 `is_straight_planar_edge`（解析引擎实际会切的边）；终版对收窄后的模型恢复**硬 Err**（第三轮曾错误降级为 WARN） | 两条既有单测绿；R40/R26..R35 仍 `Err`；6 条回归全绿 |
| **B1′ 体积带 0.8 全局下限误杀合法圆角（第四轮终审）** | `box(10) R4.9` 本分支 `Err`（ratio 0.7884），master/OCCT 权威件 `Ok`；`box(40) R19.6`、`box(20,20,19) R9.6` 同；`40³ R19.2` ratio=0.80016 距下限 0.02% | **不调数值**：体积带**资格化**（共享角点 → `band:not_applicable`）；合法性由半径恒等 + 结构 bbox + watertight 判 | 50 条 B1 回归全绿；R40 仍 `Err`（接触门 + 结构证据） |
| **B2′ 降级 WARN 属不必要放宽（第四轮终审）** | 降级后 R26/R28/R30/R32/R35（50 mm 板）全 `Ok`（ratio 0.81–0.95），OCCT 权威件判不可行；破坏性验证显示"收窄模型硬拒绝"不破坏任何合法测试 | 收窄模型**恢复硬 Err**；band 不再承担"重叠选择"的兜底，改由硬接触门 + 结构证据承担 | 上述 5 个半径全 `Err`；R40 pre-build `Err`；合法夹具/回归全绿 |

### 2.2 fixed / resolved / not_covered

- **fixed = 2**：S09（圆角必须等于请求值或显式 Err：R40/R20/静默自愈三例）与 A03（去料方向/量级，
  +46.28/+9.03）；另 F07 回归保护与 D-024 降级成功不误杀为防回归固定。
- **resolved = 2**：audited 错误输入在默认与 occt 构建上都从"静默成功"变成显式 `Err`。按 **D-023**：
  register S09 在产品层保持 open（快照丢弃 warning 的接线在 K5 前未完成），本报告只宣称"被审计的
  静默错误在求值器层被拒绝"。
- **not_covered = 4**：(a) D15.2 analytic 自愈内核通道保留（kernel 测试覆盖），产品级圆角自愈循环
  仍不可达（D-027 已记账）；(b) 被拒特征已分配的 kernel handle 不释放（trait 无 release 语义，低危）；
  (c) **体积带不覆盖重叠选择**：重叠选择的量级不再有 band 判决，合法性由半径恒等 + 结构 bbox +
  watertight 承担；解析内核的 2-chord 近似在重叠区仍会多切/少切（几何有效但量级不可闭式校准），
  这是"资格条件"的显式边界，不是遗漏；(d) 曲面/弦边选择不做接触门判决（弦边误杀的根因），其可行性
  由内核 `Err` + 半径/结构/watertight 兜底（**unproven**，记录在 `coverage_notes`）。

## 3. proven-red（两轮）

### 3.1 原始判据（基线 `92af7b5`，产品代码零改动，`.worktrees/WP-S4-red`）

| 用例 | 基线结果 | 退出码 | 基线证据摘要 |
|---|---|---|---|
| `R40_fillet_is_error_not_silent_shrink` | 运行期 FAILED | 101 | `Ok`，终体积 `191313.3772625807`（−52.17%），watertight=true，warning=None |
| `chamfer_volume_change_sign_is_correct` | 运行期 FAILED | 101 | `Ok`，终体积 `699115.2333269655`（输入 `699106.199012`，**+9.034315**）；s02_bracket 官方基线见 `docs/evidence/gate_s/report_baseline_v2.json` 的 `C-AUDIT-A03-chamfer-upper-bound`（observed **545193.632902112** > upper 545147.3502999657，verdict=lie） |
| `invariant_does_not_kill_concave_fillet` | 编译期 FAILED | 101 | `error[E0432]: unresolved import aether_lang::evaluator::verify_bevel_result`（不变量层不存在） |

### 3.2 审查回归（旧检查 `077d870`，只加测试不改产品代码）

命令：`cargo test -j 1 -p aether-lang --test wp_s4_invariants`（默认）与
`cargo test -j 1 -p aether-lang --features occt --test wp_s4_invariants -- --test-threads=1`（occt）。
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
| `crates/aether-lang/src/evaluator.rs` | 不变量层：硬接触门（直线平面-平面）+ 实测半径恒等 + 资格化体积带 + **结构极端面证据** + 每步报告 | WP-S4 主体；终版见 §4.1 |
| `crates/aether-lang/tests/wp_s4_invariants.rs` | 10 条默认 + 2 条 occt：原始三条 + 审查三回归 + D-024 + 报告可见性 + P1′ 斜面 + **B1 半跨回归 / B2 重叠硬拒 / 结构证据 / band 资格断言** | 判据 + 两轮审查回归 |
| `crates/aether-app/tests/golden_cad_benchmarks.rs` | `gold_04` 期望值更新（D-027 追认）；消息接受路径含 `cannot be built` / 实测证据三形态；audit 容忍 S12 空时间线显式拒绝 | 旧断言把 S09 静默自愈当能力 |
| `crates/aether-mcp/src/server.rs` | `test_ai_mistake_noop_boolean_and_auto_heal` 期望值更新 + `patched_source` 断言 + 合成 warning 措辞订正（D-027 追认） | 同上；审查 M3 的过度声明闭环 |
| `crates/aether-mcp/tests/wp_s9_honesty.rs` | 2 处断言路径更新（接受 JSON-RPC 显式拒绝；仍点名 radius/fillet） | WP-S4×WP-S9 合并交接（D-023 下可接受；建议 S9 owner 复核） |
| `docs/evidence/waves/WP-S4/**` | REPORT/REVIEW/proven_red/gate_s_cases/raw（含 round3/round4 原始输出） | 四件套证据 |
| `docs/evidence/gate_s/case_change_records/WP-S4{,-002,-003}.json` | 新增 | Gate-S 用例/断言变更台账（不改 `tools/gate_s/**`） |
| `docs/evidence/baseline_changes/ledger.jsonl` | D-027 ×2 + 第三轮 `gold_04` 消息路径 1 行 | 既有期望值变更记账 |

- **没碰契约**：`aether-contracts`、`T15.0b_contract.md` 零改动；未改 `crates/aether-kernel*/**`、
  未改 `tools/gate_s/**`。
- **既有测试**：0 删除、0 skip/ignore；D-027 的 2 处期望值更新 + 第三/四轮**语义变更**（R40/R20 断言
  改为点名接触门/实测证据；12 边全选夹具的 `volume_bounds` 断言改为 `band:not_applicable`；
  `gold_04`/WP-S9 接受既有诚实拒绝形态）。第三轮曾误杀的两条 `rewriter` 单测由红转绿。全部变更
  记录在 case_change_record + ledger。
- **合并**：本分支已多次 `git merge master`（`fe48a35`、`e306129`、`20354e0`、`e627859`(92d26d4)）；
  终版提交前再 `git merge master` 两次：第一次把 master 的 WP-K4/K5（D-023 降级通道 / 产品默认
  occt）/WP-I1 合入（合并时 master 为 `df80327`），冲突 2 个文件——`evaluator.rs` 的组合点（导入
  并集；cache-miss 同时保留 WP-S4 的 `step_reports` 不变量收集与 master 的 D-023
  `feature_warning` 通道；fillet 分支同时写 warning 与跑不变量）与 `ledger.jsonl`（双方追加行都
  保留，重新校验 JSONL）；合并后另修一处编译期：WP-S4 的 mcp 合成快照补
  `representation_honesty: None`（master 新增冻结字段）。第二次合并 master **`3e489d2`**（WP-I3
  装配求解器/DOF/机构）为 **clean auto-merge（0 冲突）**。最终 merge commit 的 parents 为 `01de22d`(WP-S4) + `3e489d2`(master)，合并后全部
  门禁复跑绿（§2 行 10-12，`raw/round4_merge.txt`）。
- **Gate-S（推理，未修改 Gate-S）**：`C-SILENT-fillet_too_big`（must_fail，R20）错误文本变为硬接触门
  → 仍 PASS(required_rejection)；`C-AUDIT-S12-health-r40` 求值阶段即被拒 → LIE→REFUSED；
  `C-AUDIT-A03-chamfer-upper-bound` 仍 REFUSED（理由改为 A03 方向）；正例
  `B-C-fillet-default/occt`、`C-LEAD-1/2/3` 不变；`lie_count` 只降不升。

### 4.1 为什么"收窄模型恢复硬 Err + 体积带资格化 + 结构证据"是**纠错**而不是**放宽/收紧**

1. **硬接触门恢复的依据是"收窄已修掉假阳性"，不是"把标准调严"**。第三轮为修弦边误杀，把模型
   收窄到 `is_straight_planar_edge`（解析 bevel 引擎实际会切的直线平面-平面棱边），同时错误地把
   整个模型降级为 WARN。终审的破坏性验证：**只把 WARN 改回硬 Err、收窄保持不变**，`-p aether-lang`
   全部 lib 测试（含两条伺服阀夹具）全绿——即降级对合法夹具**毫无必要**。降级放行了 R26/R28/R30/
   R32/R35 一类真实不可行请求（ratio 0.81–0.95、半径=请求，band 不触发；OCCT 权威件判其不可行），
   属**无证据的放宽**。恢复硬 Err 是收回这个放宽。
2. **体积带无法全局校准，资格化才是正确修法（不是再调数值）**。实测：合法的近半跨圆角
   `box(10,10,10) R4.9` 去料 487.473679 = 线性和 618.310812 的 **0.7884×**，精确半跨 `R5.0` 为
   0.7766×；`box(40) R19.6` 同为 0.7884×；而菱形 R13 的 0.887× 来自**12 边全选、角点重叠**的
   选择——第三轮把它当"最低合法值"并据此把下限从 0.9 调到 0.8 是**错误校准**（0.887 不是最低合法
   值，0.8 也高于 0.788）。根因：逐边闭式是**线性**和，只在特征互不作用时成立；共享角点的圆角在
   角部重叠，量级合法地低于线性和。终版因此不在数值上找平衡，而是加**资格条件**：只有
   (a) 全凸、(b) 两两不共享角点、(c) 选中边全为直线平面-平面且输入无自由曲面、(d) fillet 半径恒等
   可执行时，才做量级判定；否则记 `band:not_applicable(...)`，判据交给半径/结构/拓扑。带下限保持
   0.8（**未再调**）——它在资格内只是大损失兜底（资格内解析 2-chord 实测 ~1.36×）。
3. **R40 的"新证据"是结构 B-Rep 不变量，不是 band**。R40 的 12 边选择同样有角点重叠 → band
   `not_applicable`，所以必须另有承重证据。终版新增：**输入极端平面不得脱离结果包围盒**。切点式
   去料只修剪面、不移动面所在平面，所以合法的圆角/倒角结果必须仍达到输入 bbox 的每个"平面面极值"。
   实测：R40 结果 bbox 在 y 向从 `0..80` 缩到 `6.213..73.787`（内缩 **6.213 mm**，而板有 y=0/y=80
   平面面）→ `Err`；合法 `box(10) R4.9` bbox 逐位保持；梯形 R51/菱形 R13 的 bbox 只在**没有极端
   平面面**的 x/y 向收缩（有极端 cap 平面的 z 向保持），故不被误杀。该证据与去除率尺度无关，
   可区分 R40（0.661×，坏）与合法 0.788×：前者 bbox 内缩 6.213 mm，后者 bbox 不变。R40 同时被
   恢复的硬接触门在**构建前**拒绝（50 mm 面距 < 2×40 mm），结构证据是独立第二道。
4. **证据层级没有降级**：R40 仍 `Err`，R20 仍 `Err`，A03 仍 `Err`；6 条要求回归 + 新增 B1/B2/结构
   回归全绿；0 删除/0 skip；断言整体上更强（R40/R20 现在必须点名具体证据类型；band 资格与
   `band:not_applicable` 原因被断言）。
5. **残余代价显式记账**：重叠选择的量级没有 band 判决（§2.2-c），曲面/弦边不做接触门判决
   （§2.2-d）。这是"资格条件"的边界，不是删除判据；这些情形仍被半径恒等、方向、结构 bbox、
   watertight 与内核 `Err` 约束。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **D-023 口径**：register S09 在产品层保持 open（快照仍不带 degraded/warning 的接线属 K5）；本 WP
   只保证"被审计的静默错误变成显式 `Err`"，不宣称产品层 S09 全修。
2. **D-024 部分成功（success+warning）**：产品路径 `AutoKernel` 目前**丢弃** OCCT 的部分成功 warning，
   求值器看不到"部分施加"；若内核产出接近闭式量的结果，按"实测无异常"接受（D-024 允许部分成功），
   若半径/体积/结构偏离则 `Err`。**需要 Lead 决策**：是否接受"资格内实测带 + 资格外结构/半径证据"
   这一当前行为。
3. **体积带只在资格内**：解析 faceted 圆角资格内 `[0.8, 3]×` 闭式（资格内实测 ~1.36×，下限只是
   大损失兜底）；OCCT 真 rolling-ball 与倒角 `[0.5, 3]×`。重叠选择的量级不判定（§2.2-c）：
   2-chord 近似在角部会合法地多切/少切，逐位体积等价不在本 WP 承诺内。
4. **覆盖缺口显式记录**：selector/edge/face metadata 不可用、无新增 blend 圆柱、闭式期望不可校准、
   `band:not_applicable`、凹/混合选择等都**记录**在 `coverage_notes` / `volume_check_disabled_reason`
   并随 `EvaluationReport` 到达调用方，不伪造判决；但产品 HTTP/MCP 响应尚未把该字段序列化出去
   （属 K5/S12 接线）。**曲面/弦边选择不做接触门判决**（弦边误杀根因），其可行性由内核 `Err` +
   半径/结构/watertight 兜底（记录为 unproven）。
5. **被拒特征 handle 不释放**（低危，trait 无 release 语义）。
6. **A01 回归**：A01 由 WP-S5 修复，其 `draft_1p5_measured_1p5` / `draft_2_measured_2` 在
   `-p aether-kernel` 套件中继续全绿。
7. **【既有门禁抖动，非本 WP 引入】OCCT 并行测试堆崩溃**：`cargo test ... --features occt`（默认并行
   test 线程）在本机曾于 `aether-kernel --test auto_kernel` 出现 `STATUS_HEAP_CORRUPTION`；同一二进制
   standalone 15/15 通过，命令加 `-- --test-threads=1` 全 57 target 绿（WP-S2 REPORT §5-4 已有记录）。
   **建议 Lead 的 occt 门固定 `-- --test-threads=1`。**
