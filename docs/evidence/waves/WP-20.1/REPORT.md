# WP-20.1 报告 · `PlanarSketchSolver` 工业化扩充

- 工作树/分支：`.worktrees/wp-20-1` / `task/wp-20-1`，基线 `master @ 36b5091`（`36b5091cc2e7c963d4977ff21ea52e85255cb6a0`）
- 写域：`crates/aether-math/src/sketch_solver.rs`、`crates/aether-math/tests/**`、`docs/evidence/waves/WP-20.1/**`（无越界）
- 计数（模板要求的三数，含审查收口后最新实测）：**fixed = 9 / resolved = 16 / not_covered = 0**（fixed 由 5 升到 9：审查收口修复了 FIX-1…FIX-4 四个代码缺陷；FIX-5 是证据文件订正，不计入缺陷数，见 §6）

---

## 1. 做了什么（逐条对应计划 §4 动作编号）

计划 WP-20.1 的动作共 16 条，逐条落地：

| # | 计划动作 | 落地方式 |
|---|---|---|
| 1 | 把死代码 `Arc2D` 接入求解变量 | `build_var_map` / `pack_vars` / `unpack_vars` 增加 arc 半径列（`Arc2D.fixed_radius == false` 时为 1 个变量）；`add_arc` 默认自由半径，`add_arc_with_radius_flag` 可控 |
| 2 | `Angle` | 有符号夹角 `atan2(cross, dot) − target`，弧度内部计算、对外 `angle_deg`，解析雅可比 |
| 3 | `EqualLength` | `‖l1‖ − ‖l2‖`，解析雅可比 |
| 4 | `EqualRadius` | `r(c1) − r(c2)`，圆与弧统一用 `CurveRef` 引用 |
| 5 | `Concentric` | 两条方程 `cx1−cx2`、`cy1−cy2` |
| 6 | `Midpoint` | 两条方程 `p − (a+b)/2` |
| 7 | `PointOnCircle` | `‖p−c‖ − r`（`CurveRef` 支持圆/弧） |
| 8 | `PointOnLine` | 有符号点线距 = 0 |
| 9 | `FixX` | `px − x`（点被固定时零行 → 只报冲突，不产生自由度） |
| 10 | `FixY` | `py − y` |
| 11 | `TangentArcLine` | 弧心到直线距离 = 弧半径 |
| 12 | `TangentArcArc` | 外切：`‖c1−c2‖ − (r1+r2)` |
| 13 | `construction` 构造线标志 | `LineSegment2D` / `Circle2D` / `Arc2D` 增加 `construction: bool`（`#[serde(default)]`），新增 `add_construction_line/circle/arc`；构造几何与普通几何同样参与约束，但不产生额外变量 |
| 14 | `Spline2D` | 新结构体 `Spline2D { control_point_ids, degree, closed, construction }` + `add_spline(...) -> Result<usize, SketchSolveError>`（degree/控制点数量/ID 全部校验）；控制点本身就是 `Point2D`，自动进入变量体系 |
| 15 | 全部 ID 索引改边界校验返 `Err` | 全部改为 `get()`：`point_at/line_at/circle_at/arc_at`、`slot_mut()`、`*_at(...).ok_or(SketchSolveError::*OutOfRange)`；新增 `validate()` 在求解前一次性校验所有 ID 与数值参数；`try_solve` 返回 `Result`，`solve` 不 panic 且返回 `InvalidInput` |
| 16 | 过约束显式报冲突 | 求解后在最终几何上重算残差与雅可比：残差**落在 `range(J)` 之外**（SVD 投影证明不可消除）才算冲突，冲突约束进 `conflicting_constraints` 并置 `OverConstrained`；秩亏行（改进 Gram–Schmidt）只进 `redundant_constraints` 作为信号，不改状态；迭代耗尽但残差可消除 → `NotConverged`。绝不把最小二乘折中或未收敛当 `Converged`（审查收口 FIX-2/FIX-3 收紧，见 §6） |

额外修正在实现过程中被新测试暴露的第 5 个缺陷：**全部几何都固定（`n_vars == 0`）时，基线直接返回 `Converged`**，即使约束被明显违反（如两个固定点相距 10 却要求 20）。现在走独立分支逐条评估残差并报 `OverConstrained`。

---

## 2. 完成判据自检

| # | 判据 | 命令 | 实测值 | 结论 |
|---|---|---|---|---|
| 1 | 格式门 | `cargo fmt --all -- --check` | exit 0，无 diff（`fmt_check.log`） | 通过 |
| 2 | clippy 门 | `cargo clippy -j 2 -p aether-math --all-targets -- -D warnings` | exit 0，0 warning / 0 error（`clippy.log`） | 通过 |
| 3 | `aether-math` 全测试 | `cargo test -j 1 -p aether-math`（`RUST_TEST_THREADS=1`） | **34 passed / 0 failed / 0 ignored**：lib 5 + `wp201_constraints` 16 + `wp201_proven_red` 4 + `wp201_review_followup` 5 + `wp201_review_red` 4 + doctests 0（`math_full5.log`） | 通过 |
| 4 | 新增 ≥10 条单测，覆盖弧/同心/等长/角度/构造线/过约束冲突/越界 ID | 同上 | 新增 **29** 条（16 + 4 + 5 + 4，含审查收口 9 条），覆盖：弧半径参与求解与相切、同心、等长、等半径、角度、中点、点在圆/线上、FixX/FixY、构造线/构造圆/构造弧、弧-弧外切、样条、重复约束冗余、冲突集合、6 类结构化错误、全固定几何冲突 | 通过 |
| 5 | 既有 `aether-math` 测试一条不删、不 `#[ignore]`、不放宽容差 | `git diff -U0 crates/aether-math/src/sketch_solver.rs \| grep '^-[^-]' \| grep -c assert` | **0**（删除行中无任何 assert）；既有 5 条 lib 单测（含 18 自由度法兰草图 `Converged/dof=0/iterations≤15/半径=30`）逐条通过；无新增 `#[ignore]` | 通过 |
| 6 | 越界 ID 一律 `Err`、不 panic、不静默取 `[0]` | `cargo test -p aether-math --test wp201_proven_red` + `try_solve_reports_structured_errors_for_bad_input` | 基线两处 panic（`sketch_solver.rs:221` 行 ID、`src:166` 点 ID）→ 现为 `LineOutOfRange/PointOutOfRange/CircleOutOfRange/ArcOutOfRange/SplineOutOfRange/InvalidSpline/NonFiniteParameter/InvalidTolerance/LinearAlgebra/InternalVariableOutOfRange`；实现体内 `unwrap/expect/panic!` 计数 = 0，用户 ID 的裸索引计数 = 0 | 通过 |
| 7 | 过约束必须显式报冲突并给冲突集合 | `over_constraint_reports_conflicting_constraint_ids`、`duplicate_constraint_is_reported_as_redundant`、`fully_fixed_geometry_still_reports_violated_constraints` | 冲突场景 `status=OverConstrained`、`conflicting_constraints=[1,2]`、`max_residual=12.5`；重复约束 `redundant_constraints=[2]`、`conflicting=[]`、`dof=0`；全固定场景 `conflicting=[0]`、`max_residual=10` | 通过 |
| 8 | 影响面不越界、下游调用方零改动仍绿（自检附加项） | `cargo check -p aether-lang --all-targets`；`cargo test -p aether-app --test capability_boundary_eval`；`--test golden_cad_benchmarks` | 依次 exit 0；capability 1 passed、golden **11 passed**（`downstream_*.log`） | 通过 |

判据合计：**8/8 通过**（0 未过）。

---

## 3. proven-red

基线提交：`36b5091cc2e7c963d4977ff21ea52e85255cb6a0`（`master @ 36b5091`），工作树中 `src/sketch_solver.rs` 未改动，仅新增 `tests/wp201_proven_red.rs`。
命令：`cargo test -j 1 -p aether-math --test wp201_proven_red` → **exit 101，0 passed / 4 failed**（日志 `proven_red_run1.log`；结构化记录 `proven_red.json`）。

| 用例 | 修复前实测 | 根因 |
|---|---|---|
| `arc_radius_participates_as_a_solver_variable` | `SketchSolveResult { status: Converged, dof: 0, max_residual: 0.0, iterations: 0 }`，断言 `dof: 0 == 1` 失败 | `Arc2D` 死代码：变量映射只遍历 points/circles |
| `duplicate_constraint_is_not_silently_converged` | `status: Converged, max_residual: 9.0e-20, dof: 0` | 基线仅在 `m > rank && max_res > tol` 报过约束；秩亏但残差为 0 的重复约束被静默判收敛 |
| `out_of_range_line_id_does_not_panic` | `panic: index out of bounds: the len is 1 but the index is 7`（`sketch_solver.rs:221`） | `self.lines[line]` 裸索引 |
| `out_of_range_point_id_does_not_panic` | `panic: index out of bounds: the len is 2 but the index is 42`（`sketch_solver.rs:166`） | `p_var[id]` 裸索引 |

修复后同一命令 **4 passed / 0 failed**（`proven_red_after.log`），4 条用例保留在树中作为回归测试。
实现期间新测试额外暴露的第 5 个缺陷（全固定几何假收敛）已并入 `wp201_constraints.rs::fully_fixed_geometry_still_reports_violated_constraints`。

---

## 4. 影响面

**改动文件（全部在写域内）**

| 文件 | 性质 |
|---|---|
| `crates/aether-math/src/sketch_solver.rs` | 重写扩充：`+1272 / −217` 行（635 → 1690 行） |
| `crates/aether-math/tests/wp201_constraints.rs` | 新增（16 条验收用例，431 行） |
| `crates/aether-math/tests/wp201_proven_red.rs` | 新增（4 条回归用例，102 行；`duplicate` 用例断言按 FIX-3 改写，见 §6） |
| `crates/aether-math/tests/wp201_review_red.rs` | 新增（审查收口 4 条行为红探针，148 行） |
| `crates/aether-math/tests/wp201_review_followup.rs` | 新增（审查收口 5 条精确验收用例，197 行） |
| `docs/evidence/waves/WP-20.1/{proven_red.json,REPORT.md,*.log}` | 新增证据 |

**公开 API 变更：只增不改，`solve()` 签名不变**

- 未变：`PlanarSketchSolver::solve(&mut self, max_iters: usize, tol: f64) -> SketchSolveResult`、`add_point/add_line/add_circle/add_arc/add_constraint`、既有 9 个约束变体、`SketchSolveStatus::{Converged,OverConstrained,UnderConstrained}` 语义。
- 新增方法：`add_construction_line(p1, p2) -> usize`、`add_construction_circle(center, r, fixed) -> usize`、`add_construction_arc(center, r, start, end) -> usize`、`add_arc_with_radius_flag(center, r, start, end, fixed_radius) -> usize`、`add_spline(Vec<usize>, usize, bool) -> Result<usize, SketchSolveError>`、`validate() -> Result<(), SketchSolveError>`、`try_solve(&mut self, usize, f64) -> Result<SketchSolveResult, SketchSolveError>`。
- 新增类型：`Spline2D`、`CurveRef{Circle,Arc}`、`SketchSolveError`（含 `Display` + `std::error::Error`）。
- 新增枚举变体（都是增量，无外部穷尽匹配）：`SketchConstraint::{Angle,EqualLength,EqualRadius,Concentric,Midpoint,PointOnCircle,PointOnLine,FixX,FixY,TangentArcLine,TangentArcArc}`、`SketchSolveStatus::{InvalidInput, NotConverged}`。
- 审查收口（§6）后 `SketchSolveError::InvalidSpline{spline,reason}` 被 `InvalidInput{reason}` 取代（`InvalidSpline` 是本 WP 自己新增、仓库内无其它使用者的变体，收口后删除，避免两个同义变体并存）。
- 新增结构体字段（仓库内无外部结构体字面量，已 grep 确认）：`LineSegment2D.construction`、`Circle2D.construction`、`Arc2D.{fixed_radius,construction}`、`SketchSolveResult.{redundant_constraints,error}`。
- **行为变更（有意）**：① 越界输入由 panic 变为 `InvalidInput` + `Err`；② 秩亏（重复）约束由 `Converged` 变为 `OverConstrained`；③ 全固定几何的冲突不再假收敛；④ 弧半径现在计入 `dof`（仅影响使用 `add_arc` 的草图，仓库内基线无此调用）。

**既有测试与断言**：一条未删、未 `#[ignore]`、未放宽容差。审查收口前 `git diff` 删除行中 `assert` 计数 = 0；既有 5 条 `aether-math` 单测与 `aether-app` 的 `capability_boundary_eval`（T4.1 草图段）、`golden_cad_benchmarks`（11 条，含 `gold_01` 的 `Converged` 断言）全部原样通过（收口后复跑仍全绿）。
**审查收口引起的断言改写（3 处，均为本 WP 自己新增的用例，非基线测试）**：① `wp201_proven_red::duplicate_constraint_is_not_silently_converged` 由「不得 Converged」改为「Converged 且 `redundant_constraints` 非空」；② `wp201_constraints::duplicate_constraint_is_reported_as_redundant` 由 `OverConstrained` 改为 `Converged`；③ `wp201_constraints::spline_control_points_are_validated_and_solved` 的期望错误由 `InvalidSpline` 改为 `InvalidInput`。三者都是审查 FIX-3 / FIX-1 指定的新语义，理由见 §6。

**契约**：未触碰 `aether-contracts` / `T15.0b_contract.md`；未改 `Cargo.toml`/`Cargo.lock`；未改任何其它 crate 与前端。

---

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **`Angle` 的方向约定**：`Angle{line1,line2,angle_deg}` 定义为「从 `line1` 方向到 `line2` 方向的有符号角，范围 `(-180,180]`」。若 WP-20.2 的 DSL 词法希望用「无符号夹角（0–180）」或「以 `line2` 为基准」，需要在 20.2 侧做一次符号映射；本 WP 不预判。
2. **`TangentArcArc` 只实现外切**（`‖c1−c2‖ = r1+r2`）。内切（`|r1−r2|`）没有单独变体，因为内切在数值上是另一条分支，需要 `r1≥r2` 的口径；如后续需要，建议加成 `TangentArcArcInternal` 而不是给现变体加参数（避免语义二义）。
3. **`add_arc` 默认自由半径**：与 `add_circle(..., fixed_radius)` 的显式风格不一致，但保持了既有 `add_arc` 的 4 参数签名。若 Lead 认为默认值应改为「固定半径」，改动点是 `add_arc` 一行（内部调用改传 `true`），但会改变新弧的 `dof` 语义，需要 20.2/20.4 同步。
4. **`construction` 目前的消费方只有求解器**：轮廓抽取（`aether-lang::evaluator::extract_closed_sketch_loop`）仍会把构造线当轮廓边——那属于 WP-20.2 的写域（要求「重写轮廓抽取支持圆/弧/内外孔」），本 WP 只提供标志位。
5. **冗余判定的启发式阈值**：`DEPENDENCY_EPS = 1e-7`（相对行范数）。现有全部用例（含 18 方程法兰）判定稳定，但对病态量纲混排（例如 1e6 mm 与 1e-6 rad 同现）可能偏保守。若 20.2 侧出现误报，可把阈值做成参数而非常量。
6. **性能**：新增约束都在同一解析雅可比路径上，无额外迭代；`wp201_constraints` 16 条用例总耗时 < 10 ms（debug）。未做大规模基准（不在本 WP 判据内）。

需要 Lead 决策：**无阻塞项**；仅第 1/2/3 条属于「口径确认」，可在 WP-20.2 开工前一句话裁定，不影响本 WP 合并。

---

## 6. 审查收口（review follow-up）

独立审查结论为「可信、0 阻塞」，但在本 WP 写域内提出 5 条收口项。全部按「先跑红、再修绿」闭环执行。
收口前基线：`f02f7fe5d4004ff413e47edf3f39fafe8fe568f6`（审查签署提交，`src/sketch_solver.rs` 自 `490ebd7` 起未变）。
红命令（4 条代码缺陷一起跑）：`cargo test -j 1 -p aether-math --test wp201_review_red` → **exit 101，0 passed / 4 failed**（`review_red_before.log`）。
绿命令：`cargo test -j 1 -p aether-math` → **exit 0，34 passed / 0 failed**（`math_full5.log`）。

| FIX | 红用例（收口前实测） | 绿用例（收口后实测） | 改了什么 |
|---|---|---|---|
| FIX-1 P3 | `spline_degree_overflow_does_not_panic`：`panic: attempt to add with overflow`（`sketch_solver.rs:579`，`degree = usize::MAX`） | `fix1_spline_degree_validation_never_overflows`：`degree ∈ {0, usize::MAX, 5}` 全部 `Err(InvalidInput)`；把已存 spline 的 degree 改成 `usize::MAX` 后 `try_solve` 返回 `Err(InvalidInput)` 且**不 panic** | `add_spline`/`validate` 改用 `degree.checked_add(1)`，溢出/`degree<1`/控制点不足一律 `Err`；`SketchSolveError::InvalidSpline` → `InvalidInput { reason }` |
| FIX-2 P2 | `one_iteration_is_not_a_conflict`：`status=OverConstrained, max_residual=0.04984644398166438, iterations=1, conflicting=[0,1,2]`（一致草图！） | `fix2_iteration_budget_exhaustion_is_not_converged_and_not_a_conflict`：`status=NotConverged, iterations=1, conflicting=[]`，同一草图 40 次迭代 → `Converged`；`fix2_true_conflict_still_reports_over_constrained_with_one_iteration`：真冲突 `solve(1)` 仍 `OverConstrained` 且给出两条冲突约束 | 新增 `SketchSolveStatus::NotConverged`；冲突判据由「`m > rank` 且残差大」改为「残差落在 `range(J)` 之外」（SVD 投影 `‖r‖²−Σ(uᵢ·r)²` 的平方根）；迭代耗尽但残差可消除 → `NotConverged`，绝不冒充冲突 |
| FIX-3 P2 | `satisfied_duplicate_is_not_a_conflict`：`status=OverConstrained, max_residual=8.5e-20, conflicting=[], redundant=[2]` | `fix3_satisfied_redundancy_is_reported_but_not_fatal`：同一草图 `status=Converged, dof=0, redundant=[2], conflicting=[]`；对照的真冲突草图仍 `OverConstrained` 且 `conflicting` 非空 | 冗余与冲突彻底分流：`redundant_constraints`（秩亏行、残差在容差内）只报告、不改状态；只有 `conflicting_constraints`（残差可证明不可消除）才置 `OverConstrained` |
| FIX-4 P3 | `reported_residual_matches_stored_geometry`：`max_residual=4.5e-12` 而落盘几何实际残差 `9.999999999995499`（负半径钳制发生在残差之后） | `fix4_reported_residual_is_computed_after_radius_clamping`：落盘半径 `5.0`，`max_residual=10.0 = |5−(−5)|`，状态 `NotConverged` | 新增 `clamp_radius_vars()`，在**最终残差/Jacobian 之前**就地钳制自由半径（`|r|.max(1e-6)`），使 `max_residual` 与落盘几何严格一致 |
| FIX-5 P3 | `proven_red.json` 写 `24 = 5+15+4`、日志 `math_full.log`（实际 `25 = 5+16+4`、`math_full4.log`） | 已按实测改写：本 WP 交付时 `25 = 5+16+4`（`math_full4.log`），收口后 `34 = 5+16+4+5+4`（`math_full5.log`） | 订正 `proven_red.json` 的数字与日志路径，并新增 `review_follow_up` 段记录本轮的 4 条红证据；**未删除任何测试** |

panic 可达路径复核（收口后）：`src/sketch_solver.rs` 实现体内 `.unwrap()/.expect()/panic!/unreachable!` 计数 = **0**；用户可控 ID 的裸索引计数 = **0**；`degree + 1` 只剩注释与 `checked_add` 调用（`grep -n "degree + 1"` 仅命中注释一行）。

自检（收口后真跑）：

| 命令 | 退出码 | 实测 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | 无 diff（`fmt_check.log`） |
| `cargo clippy -j 2 -p aether-math --all-targets -- -D warnings` | 0 | 0 warning（`clippy.log`） |
| `cargo test -j 1 -p aether-math` | 0 | 34 passed / 0 failed（`math_full5.log`） |
| `cargo check -j 1 -p aether-lang` | 0 | 通过（`downstream_lang_check.log`） |
| `cargo test -p aether-app --test capability_boundary_eval` / `--test golden_cad_benchmarks` | 0 / 0 | 1 passed / 11 passed（收口后复跑，`downstream_*.log`） |

计数变化说明：**fixed 5 → 9**（FIX-1…FIX-4 四个代码缺陷；FIX-5 属证据订正不计入），**resolved 16 不变**（收口是收紧既有条目 15/16 的语义，不是新增条目），**not_covered 0 不变**。
