# WP-20.1 第二轮收口复审（独立无记忆审查）

- 工作树：`G:/newcad/.worktrees/wp-20-1`，分支 `task/wp-20-1`
- 被审范围：`f02f7fe..HEAD`，`HEAD = 1da946927d0b5c7e5b99a8bb77a80c7a27a31798`
- 复核者：未参与实现、未参与第一轮审查；只认代码、`git diff` 与现场命令实测输出
- 全部原始输出（含所有失败日志、还原后复跑）：`docs/evidence/waves/WP-20.1/review_followup_rerun.log`

## 0. 结论

**可信（准予合并）。**

5 项 FIX 全部实测红→绿闭环，且经 4 组破坏性还原确认"修复确实承载判据"（不是报告自述）；既有测试的 3 处改动全部属于**修正一个已被证明错误的期望值**，**零放宽、零 `#[ignore]`、零删除、零降级为弱断言**；写域 100% 合规，`Cargo.toml`/`Cargo.lock` 零改动；`src/sketch_solver.rs` 内 `unwrap/expect/panic!/unreachable!` 命中 = 0，9 组恶意输入实测不 panic。

附 **4 条非阻塞观察**（见 §7），均不影响合并。

## 1. 逐条验证 5 项 FIX

所有 4 组破坏性验证都遵循同一流程：改一处 hunk → 跑定向用例拿到红（含 exit code 与失败摘要）→ `git checkout -- crates/aether-math/src/sketch_solver.rs` 完整还原 → 复跑拿到绿 → `git status --short` 干净。

### FIX-1 `add_spline` 的 `degree + 1` 溢出 panic

- **我的红证据**：把 `checked_add` 块整体退回裸 `let required = degree + 1;`（即 `f02f7fe` 逻辑），`cargo test -p aether-math --test wp201_review_red spline_degree` → **exit 101**，`panicked at crates\aether-math\src\sketch_solver.rs:583:24: attempt to add with overflow`；定向用例 `fix1_spline_degree_validation_never_overflows` 同样 exit 101 同一 panic。行号与 `proven_red.json` 记录的收口前 `sketch_solver.rs:579` 一致（`git show f02f7fe:… | grep -n "degree + 1"` 命中第 579 行）。
- **我的绿证据**：还原后 `fix1_spline_degree_validation_never_overflows` 绿；`degree ∈ {0, usize::MAX, 5}` 一律 `Err(InvalidInput{..})`；把**已存** spline 的 `degree` 改成 `usize::MAX` 后 `try_solve` 返 `Err(InvalidInput)` 且不 panic（`validate()` 也换成 `checked_add`）。
- **是否解决根因**：**是**。两处 `degree + 1`（`add_spline`、`validate`）都换成 `checked_add(1)`，溢出/`degree < 1`/控制点不足统一 `Err`；`SketchSolveError::InvalidSpline{spline,reason}` 合并为 `InvalidInput{reason}` 避免双同义变体。`grep -n "degree + 1"` 只剩注释一行。

### FIX-2 不收敛被冒充成冲突

- **我的红证据**：把"残差落在 `range(J)` 之外"判据退回无条件扫描（`if unavoidable > conflict_tol` → `if unavoidable >= 0.0`）→ `cargo test --test wp201_review_followup` **exit 101**（3 failed）：
  `fix2_iteration_budget_exhaustion_is_not_converged_and_not_a_conflict` 失败，`left: OverConstrained / right: NotConverged`，`res = {status: OverConstrained, max_residual: 0.04984644398166438, iterations: 1, conflicting_constraints: [0,1,2]}`；behavior-red 探针 `one_iteration_is_not_a_conflict` 同样 exit 101 红（`wp201_review_red` 2 failed）。
  如实说明：这次粗暴倒退同时短路了"命名最差行"的兜底分支，故 `fix3`/`fix4` 也被连带打红（属该倒退的副作用，FIX-3/FIX-4 的**定点**红证据见下面第 3、4 条）。
- **我的绿证据**：还原后 `res.status = NotConverged`、`iterations = 1`、`max_residual = 0.0498…` 照实返回、`conflicting_constraints = []`；同一草图 `solve(40, …)` → `Converged`。**真冲突对照** `fix2_true_conflict_still_reports_over_constrained_with_one_iteration` 在 `solve(1, …)` 仍 `OverConstrained` 且同时列出 `short`/`long`。
- **是否解决根因**：**是**。判据由"残差 > 容差即冲突"换成 SVD 投影：`unavoidable = sqrt(‖r‖² − Σ_{i<rank}(uᵢ·r)²)`，只有落在 `range(J)` 正交补的部分才可能是不可消除的矛盾；`max_res > conflict_tol` 且 `unavoidable ≤ conflict_tol` → `NotConverged`。数学上在 LM 停点（`Jᵀr → 0`）该判据是精确的：停点处 `r ⊥ range(J)`，故 `unavoidable = ‖r‖`。三态拆分与"迭代耗尽 != 冲突"的语义落地。

### FIX-3 已满足的冗余约束被报 `OverConstrained`

- **我的红证据**：**只**把状态判定退回 `if !conflicting.is_empty() || !redundant.is_empty() {`（其余保持收口后）→ 三个用例**同时** exit 101，全部 `left: OverConstrained / right: Converged`：
  ① `wp201_review_followup::fix3_satisfied_redundancy_is_reported_but_not_fatal`；② `wp201_constraints::duplicate_constraint_is_reported_as_redundant`；③ `wp201_proven_red::duplicate_constraint_is_not_silently_converged`。
- **我的绿证据**：还原后同一草图 `status = Converged`、`dof = 0`、`redundant_constraints = [duplicate]`、`conflicting_constraints = []`；对照的真冲突草图（100 与 125 同点距）仍 `OverConstrained` 且 `conflicting` 非空。
- **是否解决根因**：**是**。冗余（秩亏、残差在容差内）与冲突（残差可证明不可消除）彻底分流：前者只写 `redundant_constraints`，不改状态；只有后者置 `OverConstrained`。上一条红证据同时证明：**改写后的三处断言在旧逻辑下都是红的**，判据没有被稀释。

### FIX-4 半径钳制晚于残差计算

- **我的红证据**：删掉最终残差/雅可比之前的 `self.clamp_radius_vars(&mut x, &c_var, &a_var)?;`（钳制只剩 `unpack_vars` 里的那一次）→ `wp201_review_red` **exit 101**：`reported_residual_matches_stored_geometry` 失败，`max_residual=0.0000000000045004000526205346 but the stored geometry gives 9.999999999995499`；`fix4_reported_residual_is_computed_after_radius_clamping` 定向跑 **exit 101** 同一行。这两个数字与 `proven_red.json` 记录的收口前观测完全一致，交叉印证了 FIX-5 记的数字不是编的。
- **我的绿证据**：还原后落盘 `arcs[arc].radius = 5.0`，`max_residual = 10.0 = |5 − (−5)|`，与落盘几何严格自洽，状态 `NotConverged`（诚实：钳制改变了几何，残差就是 10）。
- **是否解决根因**：**是**。`clamp_radius_vars()` 在最终 `EvalCtx` 之前就地钳制全部自由半径（`|r|.max(1e-6)`），与 `unpack_vars()` 的落盘规则**逐字相同**（都是 `value.abs().max(1e-6)`），因此报告值必然描述落盘几何；`unpack_vars` 的钳制保留为兜底。

### FIX-5 `proven_red.json` 数字/路径陈旧

- **我的红证据（陈旧项实测确认）**：`git show f02f7fe:docs/evidence/waves/WP-20.1/proven_red.json` 里写着 `"log": ".../math_full.log"` 与 `"summary": "… = 24 passed"`；而该提交下 `git ls-tree` 实际只有 `math_full4.log`（`math_full.log` **不存在**），且 `wp201_constraints.rs` 该提交已有 **16** 条 `#[test]`，故真实总数是 `5+16+4 = 25`。旧数字/路径确系陈旧。
- **我的绿证据**：现文件写 `34 = 5 + 16 + 4 + 5 + 4`（log `math_full5.log`），并保留 `previous_measurement` 记录旧的 24 与 `math_full4.log` 的 25，另加 `review_follow_up` 段记录 4 条红证据。我实测全库 **34 passed / 0 failed / 0 ignored**，与文件一致；`math_full4.log`/`math_full5.log` 提交内容分别是 5+16+4 与 34，均与本次实测吻合。
- **是否解决根因**：**是**。数字与路径按实测改写，且**没有为迁就旧数字删测试**：测试数只增不减（收口前 25 → 现在 34，新增 9 条全部在树）。

## 2. 红线核查：既有测试文件被改动（本轮最大风险）

`git diff f02f7fe..HEAD -- crates/aether-math/tests/` 的**全部删除行**只有 3 处断言位点（外加 2 行注释），逐条判定如下。

**判定口径**：A = 修正一个被证明错误的期望值（允许）；B = 放宽容差/减少覆盖（不允许）。

### 改动 1 —— `wp201_constraints.rs` · `spline_control_points_are_validated_and_solved`：**A**

```diff
     let too_few = solver.add_spline(vec![c0, c1], 3, false);
-    assert!(matches!(
-        too_few,
-        Err(SketchSolveError::InvalidSpline { spline: 1, .. })
-    ));
+    assert!(matches!(too_few, Err(SketchSolveError::InvalidInput { .. })));
```

- 判定依据：`InvalidSpline` 变体是 FIX-1 明确要求删除的（"应改为边界校验返 `Err(InvalidInput)`"），其 `spline` 字段随之消失，旧断言**在类型层面已不可写**。这不是把精确值换区间，而是变体改名后的必然改写。
- 严格性代价（如实记录）：旧断言额外钉住了 `spline: 1`，新断言只钉住变体；同一用例紧接着仍有 `bad_id` → `PointOutOfRange { point: 99, .. }` 的精确断言，ID 校验覆盖未减。
- 无 `assert_eq!→assert!` 降级、无区间化、无 `is_ok()`。

### 改动 2 —— `wp201_constraints.rs` · `duplicate_constraint_is_reported_as_redundant`：**A**

```diff
     let res = solver.solve(40, 1e-10);
 
-    assert_eq!(res.status, SketchSolveStatus::OverConstrained, "res={res:?}");
+    // FIX-3 (review follow-up): a duplicate that is *satisfied* is redundancy, not a conflict.
+    // It must be reported, but it must not flip an otherwise converged sketch to OverConstrained.
+    assert_eq!(res.status, SketchSolveStatus::Converged, "res={res:?}");
     assert!(res.redundant_constraints.contains(&duplicate), "res={res:?}");
     assert!(res.conflicting_constraints.is_empty(), "res={res:?}");
```

- 判定依据：用例名叫 `…is_reported_as_redundant`，旧期望却要求 `OverConstrained`——旧期望本身与用例语义相悖，是 `490ebd7` 里"任一集合非空即 OverConstrained"这条错误规则的产物。FIX-3 正是判定"已满足的重复约束不得顶成冲突"。
- 改写是 `assert_eq!` → `assert_eq!`（精确等值，未降级），且保留了 `redundant_constraints` 与 `conflicting_constraints.is_empty()` 两条断言，覆盖不减。
- 强化证据：破坏性 D（只退回状态判定行）下此用例 **exit 101 变红**，说明改写后它对症结的鉴别力**高于**旧断言。

### 改动 3 —— `wp201_proven_red.rs` · `duplicate_constraint_is_not_silently_converged`：**A（且是覆盖增强）**

```diff
     let res = solver.solve(30, 1e-10);
 
-    // The sketch is over-defined (three equations, rank two). Today the solver only looks at the
-    // residual, which is ~0, and reports Converged — a silent lie.
-    assert_ne!(
-        res.status,
-        SketchSolveStatus::Converged,
-        "a duplicated constraint must be reported as over-constrained: {res:?}"
-    );
+    // The sketch is over-defined (three equations, rank two) but consistent: the duplicate must be
+    // reported as redundancy rather than silently ignored (pre-fix: no signal at all), and it must
+    // not be dressed up as a conflict (review follow-up FIX-3).
+    assert_eq!(res.status, SketchSolveStatus::Converged, "res={res:?}");
     assert_eq!(res.dof, 0, "res={res:?}");
+    assert!(
+        !res.redundant_constraints.is_empty(),
+        "the duplicated constraint must be reported: {res:?}"
+    );
+    assert!(res.conflicting_constraints.is_empty(), "res={res:?}");
```

- 判定依据：这是一处**被证明已经空转**的期望值。旧断言 `assert_ne!(Converged)` 在 `f02f7fe`（含"冗余即 OverConstrained"的缺陷逻辑）下**恒为绿**，即它已无法再抓它声称要抓的 bug（正文注释所述的"reports Converged"只对基线 `36b5091` 成立）。改写后新增 `!redundant_constraints.is_empty()` 与 `conflicting_constraints.is_empty()` 两条断言，**断言数从 1 增到 3**。
- 强化证据：破坏性 D 下此用例 **exit 101 变红**（`left: OverConstrained / right: Converged`）——改写后的版本能抓住 `f02f7fe` 的逻辑，旧版本抓不住。这是"提高鉴别力"，不是"放宽"。
- 唯一代价：用例名仍是 `…is_not_silently_converged`，而现在 `status == Converged`；语义靠 `redundant_constraints` 非空承载，注释已写明。属命名与断言的表述错位，非覆盖缺失。

### 全局扫描结论

- `git diff f02f7fe..HEAD -- crates/aether-math/tests/ | grep '^-[^-]'` 的删除行**全部**落在这 3 处（其余为 2 行过期注释）。
- 全库 `grep -nE '#\[ignore\]|#\[should_panic' crates/aether-math/tests/` → **0 命中**。
- 无 `assert_eq!`→`assert!`、无精确值→区间、无 `is_ok()`/`is_err()` 替换既有断言（`result.is_err()` 唯一命中在**新增**文件 `wp201_review_red.rs` 的显式"不得 panic"探针里，且更强的 `matches!(InvalidInput)` 断言在新增的 `wp201_review_followup.rs` 中同时存在）。
- 测试只增不减：`wp201_constraints` 16 条（收口前后不变）、`wp201_proven_red` 4 条（不变）、新增 `wp201_review_red` 4 条 + `wp201_review_followup` 5 条；总数 25 → 34。
- **判定汇总：修正错误期望 3 处 | 放宽断言 0 处。**

## 3. 破坏性验证（4 组，全部红→绿复现）

| # | 破坏的 hunk | 红证据 | 还原后 |
|---|---|---|---|
| A | FIX-2 `if unavoidable > conflict_tol {` → `if unavoidable >= 0.0 {` | `wp201_review_followup` exit 101（3 failed；fix2 关键失败：`OverConstrained` vs 期望 `NotConverged`，`max_residual=0.04984644398166438`）；`wp201_review_red` exit 101（2 failed：`one_iteration_is_not_a_conflict`、`satisfied_duplicate_is_not_a_conflict`） | `git checkout --` 后 `wp201_review_red` exit 0（4 passed） |
| B | 删掉最终残差前的 `clamp_radius_vars()` 调用 | `wp201_review_red` exit 101：`max_residual=4.5004000526e-12 but the stored geometry gives 9.999999999995499`；`fix4_*` 定向 exit 101 | 还原后 exit 0（4 passed） |
| C | `checked_add` 块退回 `let required = degree + 1;` | `spline_degree_overflow_does_not_panic` exit 101（`attempt to add with overflow` @ `src/sketch_solver.rs:583`）；`fix1_*` 定向 exit 101 同一 panic | 还原后全绿 |
| D | 仅 FIX-3 状态判定退回 `|| !redundant.is_empty()` | fix3 / `duplicate_constraint_is_reported_as_redundant` / `duplicate_constraint_is_not_silently_converged` **三个都 exit 101**，全部 `left: OverConstrained / right: Converged` | 还原后全绿 |

收尾 `git status --short`：仅剩本轮新增的证据文件（提交前），**源码与测试零残留改动**。

## 4. 现场复跑（本机实测，非引用报告）

| 命令 | 退出码 | 实测 |
|---|---|---|
| `cargo fmt --all -- --check` | **0** | 无 diff |
| `cargo clean -p aether-math` 后 `cargo clippy -j 2 -p aether-math --all-targets -- -D warnings` | **0** | `warning`/`error` 行数 **0**（强制重建后复验，排除缓存回放） |
| `cargo test -j 1 -p aether-math` | **0** | **34 passed / 0 failed / 0 ignored**：lib 5 + `wp201_constraints` 16 + `wp201_proven_red` 4 + `wp201_review_followup` 5 + `wp201_review_red` 4 + doctests 0 |
| `cargo check -j 1 -p aether-lang` | **0** | 通过 |
| `cargo test -j 1 -p aether-app --test golden_cad_benchmarks --test capability_boundary_eval` | **0 / 0** | 11 passed / 1 passed（补充核：状态语义变更的下游影响） |

实现方声称的 `34 passed` **属实**；`fixed/resolved/not_covered = 9/16/0` 亦可追溯（§1 需求表恰 16 行 = resolved；`fixed = 5（原）+ 4（FIX-1…4）= 9`，FIX-5 为证据订正不计入，口径已在 REPORT §6 写明）。

## 5. panic 面核查

- `grep -nE "unwrap\(\)|expect\(|panic!|unreachable!|unimplemented!|todo!" crates/aether-math/src/sketch_solver.rs` → **0 命中**。
- 剩余可能 panic 的机制逐类排查：
  - 整数溢出：`degree + 1` 已改 `checked_add`（`add_spline`、`validate` 两处）；其余 `+ 1` 命中只有 `grad_point` 的 `idx + 1`、`pack_vars`/`unpack_vars`/`var_value` 的 `*idx + 1`（`idx` 全部来自 `build_var_map` 的连续计数器，上界 `n_vars`）与 `iters = iter + 1`（`iter < max_iters`）。**用户不可控**。
  - 裸索引：`self.points[i]` 等 8 处全部由 `enumerate()` 的循环下标索引同长度向量；`grad_point`/`grad_scalar` 用 `.get(id)` + `idx + 1 < row.len()` 双重防护；`slot_mut` 走 `.get_mut()`。
  - 切片/矩阵：`svd.u.column(column)`（`column < rank ≤ min(m,n) = u.ncols()`）、`DMatrix::zeros(m, n_vars)`（`constraints` 非空保证 `m ≥ 1`）均无越界分支；`max_by` 返回 `Option` 已判空。
  - `src/sketch_solver.rs` **整份文件（含其内联 `#[cfg(test)] mod tests`）** 对上述四种模式 0 命中；`expect`/`unwrap` 只出现在 `crates/aether-math/tests/**` 的测试代码里。
- **实测**：另建临时探针（跑完即删，未入库）9 组恶意输入：`degree = usize::MAX`、空控制点表、已存 `degree = usize::MAX`、`usize::MAX` 的 point/line/circle/arc ID、`NaN`/`INF` 参数与半径、零长度线 + `TangentArcLine`/`TangentArcArc`、`tol ∈ {0, −1, NaN, INF, 1e-300}` × `max_iters = 0`、`max_iters = usize::MAX/2`、含非法 ID 的 spline——**全部不 panic、不挂死，探针 exit 0**。
- **结论：用户输入可达路径上的 panic 数 = 0 处。**

## 6. 写域与产物合规

- `git diff f02f7fe..HEAD --name-status`：`M src/sketch_solver.rs`、`M/A tests/*`（4 个）、`M/A docs/evidence/waves/WP-20.1/*`（8 个）——**100% 落在声明写域**，越界文件 0 个。
- `git diff f02f7fe..HEAD -- Cargo.toml Cargo.lock crates/*/Cargo.toml` → **空**（零改动）。
- `docs/evidence/waves/WP-20.1/REVIEW.md` → **未改**（第一轮签署文件原样保留）。
- `InvalidSpline` 已在全库消失，无残留引用；下游仅以 `==`/`assert_eq!` 比较 `SketchSolveStatus`，无外部穷尽 `match`，新增 `NotConverged` 不破坏源码兼容（`aether-lang` check 与 `aether-app` 两个测试均实测通过）。

## 7. 非阻塞观察（不影响本次签发，建议 WP-20.2 酌情处理）

1. `clamp_radius_vars()` 返回 `Result<(), SketchSolveError>`，但内部只有 `Ok(())` 一条路径（`values.get_mut` 失败即跳过）。属 API 噪声，可改返回 `()`。
2. `InvalidSpline{spline, reason}` → `InvalidInput{reason}` 后，`reason` 文案在全库**无任何断言**（旧断言里唯一钉住的 `spline` 索引也随字段消失）。属诊断字符串覆盖的降档，非语义覆盖缺失；若要补，只需在 `fix1_*` 里加一条 `error` 含 `"degree"` 的断言。
3. FIX-2 判据是 LM 停点处的一阶（`range(J)` 正交补）证明：停点满足 `Jᵀr → 0`，此时 `unavoidable = ‖r‖` 精确；若因预算耗尽停在非驻点，判据偏向 `NotConverged`（保守，不会假报冲突）。对"完美退化 + 零雅可比行 + 非零残差"的角落，结论与 `f02f7fe` 同（不构成回归），无测试钉住该角落。
4. `redundant_constraints` 的语义是"线性相关（秩亏）"而非"已满足的重复"：在 `NotConverged` 场景下它可能列出尚未满足的相关约束。当前测试只钉"已满足"场景，字段文档（`SketchSolveResult`）建议补一句区分。

## 8. 签发

**可信（准予合并），阻塞项 0 条。**
