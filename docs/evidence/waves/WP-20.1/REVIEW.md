# WP-20.1 独立审查报告 · `PlanarSketchSolver` 工业化扩充

- 审查对象：`task/wp-20-1` / HEAD `490ebd7f540e528d10197ddcbeec540d9188144b`，基线 `master @ 36b5091`
- 审查方式：独立无记忆审查，未参与实现；全部结论以 `git diff`、现场 `cargo` 实测与破坏性验证为准，不采信 REPORT 自述
- 审查时间：2026-12-13
- 结论：**可信（准予合并）**；4 条非阻塞问题（P2×2 / P3×3，见 §E），0 条阻塞项

---

## A. 写域与红线审计

### A.1 改动落点（命令与实测）

```
$ git diff --stat 36b5091..HEAD
 crates/aether-math/src/sketch_solver.rs            | 1489 +++++++++++++++++---
 crates/aether-math/tests/wp201_constraints.rs      |  431 ++++++
 crates/aether-math/tests/wp201_proven_red.rs       |   94 ++
 docs/evidence/waves/WP-20.1/{REPORT.md,*10 个 log,proven_red.json}
 14 files changed, 2160 insertions(+), 217 deletions(-)
```

`git diff --name-only 36b5091..HEAD` 的 14 个文件 **100% 落在**白名单
`crates/aether-math/src/sketch_solver.rs`、`crates/aether-math/tests/**`、`docs/evidence/waves/WP-20.1/**`：**无越界**。

### A.2 既有测试/断言未被削弱

| 检查 | 命令 | 实测 |
|---|---|---|
| 删除行中的 `assert` | `git diff 36b5091..HEAD -- crates/aether-math \| grep -E "^-.*\bassert"` | **0 条** |
| 删除的 `#[test]` | 同上 `grep -E "^-.*#\[test\]"` | **0 条** |
| 新增 `#[ignore]` | `git diff ... \| grep -E "^\+.*#\[ignore"` | **0 条** |
| 源文件内 `#[test]` 计数 | `git show 36b5091:.../sketch_solver.rs \| grep -c` | 基线 1 → 当前 1 |
| 既有单测模块逐字节比对 | `diff -u <(awk '/#\[cfg\(test\)\]/{f=1} f' 基线) <(同 HEAD)` | **完全一致（121 行 = 121 行）** |
| 容差常数 | 对照基线 `svd_cutoff = 1e-8` 与新增 `RANK_EPS = 1e-8` | 等值，未放宽 |

删除的 217 行里出现的 `1e-12 / 1e-8 / tol` 全部是**实现体**内的除零下限与 SVD 秩阈值（基线
`:432 let svd_cutoff = 1e-8`、`.max(1e-12)`），不是断言，也不是被放宽的判据。

### A.3 依赖清单未动

```
$ git diff --name-only 36b5091..HEAD | grep -E "Cargo\.(toml|lock)"
(空)
```

---

## B. 根因与破坏性验证（亲手做，红→绿，全部还原）

### B.1 `proven_red.json` 的 4 条是否指向核心逻辑

| 用例 | 是否核心 | 判据 |
|---|---|---|
| `arc_radius_participates_as_a_solver_variable` | 是 | 断言 `dof == 1`，直接检验 `build_var_map` 是否登记弧半径；破坏该 hunk 后复现出基线同一条失败文本（见 B.2-①） |
| `duplicate_constraint_is_not_silently_converged` | 是 | 断言 `status != Converged`，直接检验「秩亏但残差为 0」是否被静默判绿；破坏 `status` 判据后复现基线数值 `max_residual = 9.000042971735213e-20, iterations = 3`（见 B.2-②） |
| `out_of_range_line_id_does_not_panic` | 是 | `catch_unwind` + `assert_ne!(status, Converged)`，直接检验裸索引；破坏 `line_at` 后复现基线 panic 文本 `len is 1 but the index is 7`（见 B.2-③） |
| `out_of_range_point_id_does_not_panic` | 是 | 同上；破坏 `point_at` 后复现 `len is 2 but the index is 42`（见 B.2-③） |

结论：4 条都不是「表层加个 `if` 压症状」——它们分别在变量映射、秩判定、两处 ID 访问路径上断言
**行为**，且 4 条在基线源码上确实红（我以破坏性回退复现了同一批失败文本，见下）。

### B.2 破坏性验证（4 组，逐一红→绿，还原后工作树干净）

每组都用 `git checkout -- crates/aether-math/src/sketch_solver.rs` 完整还原，并复跑确认变绿；
每组结束后 `git status --short` 为空。

**① 拆掉 `build_var_map` 的弧半径登记**（`sketch_solver.rs:789-794`）

```
$ cargo test -j 1 -p aether-math --test wp201_proven_red --test wp201_constraints
exit=101
failures:
    arc_radius_solved_from_tangent_arc_line
    construction_geometry_is_flagged_and_still_solved
    equal_radius_between_circle_and_arc
    tangent_arc_arc_is_external_tangency
test result: FAILED. 12 passed; 4 failed   (wp201_constraints)

$ ... --test wp201_proven_red
exit=101
arc_radius_participates_as_a_solver_variable FAILED
assertion `left == right` failed: ... got SketchSolveResult { status: Converged, dof: 0,
max_residual: 0.0, iterations: 0, ... }   ← 与 proven_red.json 记录的「修复前」逐字一致
test result: FAILED. 3 passed; 1 failed
```

还原后：`16 passed / 4 passed`，exit 0。

**② 去掉「冗余」(秩亏) 对 status 的贡献**（`sketch_solver.rs:1515`，把
`|| !redundant.is_empty()` 删除）

```
$ cargo test -j 1 -p aether-math duplicate_constraint
exit=101
duplicate_constraint_is_reported_as_redundant FAILED
assertion `left == right` failed: res=SketchSolveResult { status: Converged, dof: 0,
max_residual: 9.000042971735213e-20, iterations: 3, conflicting_constraints: [],
redundant_constraints: [2] }   left: Converged  right: OverConstrained
```

这条与 `proven_red.json` 记录的基线实测值（`9.000042971735213e-20`、`iterations: 3`）**逐位一致**，
证明「修复前静默判收敛」的记录不是编的。还原后绿。

**③ 把 `point_at` / `line_at` 退回裸索引**（`sketch_solver.rs:609-623` → `&self.points[id]` / `&self.lines[id]`）

```
$ cargo test -j 1 -p aether-math --test wp201_proven_red
exit=101
out_of_range_line_id_does_not_panic FAILED
  panicked at sketch_solver.rs:616: index out of bounds: the len is 1 but the index is 7
out_of_range_point_id_does_not_panic FAILED
  panicked at sketch_solver.rs:611: index out of bounds: the len is 2 but the index is 42
test result: FAILED. 2 passed; 2 failed

$ cargo test -j 1 -p aether-math --test wp201_constraints
exit=101
failures: spline_control_points_are_validated_and_solved, try_solve_reports_structured_errors_for_bad_input
test result: FAILED. 14 passed; 2 failed
```

panic 文本与 `proven_red.json` 记录（基线 `:221` 行 ID / `:166` 点 ID）同源；基线源码核对：
`/tmp/wp201/base_solver.rs:221 let l = &self.lines[line];`、`:166 if let Some(idx) = p_var[id]`。还原后绿。

**④ 拆掉「全固定几何」独立分支**（`sketch_solver.rs:1376`，`if n_vars == 0` → `if false`）

```
$ cargo test -j 1 -p aether-math --test wp201_constraints fully_fixed
exit=101
fully_fixed_geometry_still_reports_violated_constraints FAILED
thread panicked at nalgebra-0.33.3/src/linalg/svd.rs:122:9:
  "Cannot compute the SVD of an empty matrix."
```

说明 REPORT §1 所称「第 5 个缺陷」不是凑数：没有该分支，`n_vars == 0` 的草图会直接在 nalgebra 里
panic（用户可达路径）。还原后绿。

### B.3 `unwrap()/expect()/panic!()` 与裸索引

```
$ grep -nE "unwrap\(\)|expect\(|panic!|unreachable!" crates/aether-math/src/sketch_solver.rs
(0 条)
```

裸索引仍有 15 处（`p_var[i]` / `c_var[i]` / `a_var[i]` / `self.points[i]` / `self.circles[i]` /
`self.arcs[i]` / `row[idx]` / `jac[(i,j)]`），逐条核对：`i` 全部来自 `enumerate()` 或同长映射
（`pack_vars/unpack_vars/build_var_map`），`row[idx]` 有 `idx + 1 < row.len()` / `idx < row.len()`
前置守卫；**没有任何用户传入 ID 被当作裸下标**。

真正的 panic 面只剩两处（均为非 ID 输入，见 §E-3 / §E-5，非阻塞）。

### B.4 过约束是否真报冲突（不是把最小二乘当成功）

用临时探针实测（探针文件跑完即删，未留在树中）：

```
PROBE_OVER horizontal=0 short=1 long=2 -> status=OverConstrained dof=0
  conflicting=[1, 2] redundant=[] max_res=12.500000 iters=40 p_free=(112.500000, -0.000000)
PROBE_DUP dup=2 -> status=OverConstrained dof=0 conflicting=[] redundant=[2] max_res=9.000e-20
PROBE_ALL_FIXED satisfied_eq      -> Converged dof=0 conflicting=[] redundant=[] max_res=0
PROBE_ALL_FIXED zero_row_satisfied-> Converged dof=0 conflicting=[] redundant=[] max_res=0
```

- 冲突集合 `[1, 2]` 正确（就是那两条互斥的 100 / 125 距离约束），最小二乘折中解 `x=112.5` 被明确
  标成 `OverConstrained` 而不是 `Converged`：**符合判据**；
- 全固定几何：约束被违反 → `OverConstrained`；约束被满足 → `Converged`：**语义正确**。

---

## C. 现场复跑（自己跑，不信报告）

环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/wp-20-1`、`RUST_TEST_THREADS=1`、`cargo/rustc 1.99.0`；
输出重定向到文件后 `tail`（未使用 `tee`）。

| # | 命令 | 实测 |
|---|---|---|
| 1 | `cargo fmt --all -- --check` | **exit 0**，无输出 |
| 2 | `cargo clippy -j 2 -p aether-math --all-targets -- -D warnings`（先 `touch` 源文件强制重编） | **exit 0**，`Checking aether-math ... Finished`，0 warning |
| 3 | `cargo test -j 1 -p aether-math` | **exit 0，25 passed / 0 failed / 0 ignored**（lib 5 + `wp201_constraints` 16 + `wp201_proven_red` 4 + doctests 0） |
| 4 | `cargo check -j 1 -p aether-lang --all-targets` | **exit 0** |
| 5 | `cargo test -j 1 -p aether-app --test capability_boundary_eval` | **exit 0，1 passed / 0 failed**（T4.1 草图段：rect=Converged/over=OverConstrained/under=UnderConstrained/tan 解出 y≈30） |
| 6 | `cargo test -j 1 -p aether-app --test golden_cad_benchmarks` | **exit 0，11 passed / 0 failed**（含 `gold_01` 的 `Converged` 断言） |

下游源码核对：`aether-lang::evaluator` 只 `add_point/add_line/add_circle` + 9 个既有约束，
`let _res = solver.solve(...)` 忽略 status；`Arc2D` 在本仓库**无第二处使用**，`SketchSolveStatus`
无外部穷尽 `match`，`SketchSolveResult` 无外部结构体字面量 → 新增变体/字段不会破下游（实测 4/5/6 亦印证）。

---

## D. REPORT 诚实性

| REPORT 声明 | 我的实测 | 判定 |
|---|---|---|
| 判据 1 fmt exit 0 | exit 0，无 diff | 相符 |
| 判据 2 clippy exit 0 / 0 warning | 强制重编后 exit 0 | 相符 |
| 判据 3 `25 passed = 5 + 16 + 4 + 0` | 25 passed（5/16/4/0） | 相符 |
| 判据 4 新增 20 条（16 + 4） | 16 + 4 = 20 | 相符 |
| 判据 5 删除行 assert 计数 0、无 ignore、既有 5 条 lib 单测原样 | 0 / 0 / 单测模块 121 行逐字节一致 | 相符 |
| 判据 6 越界 ID 一律 Err、不 panic | 3 组破坏性回退均复现基线 panic，修复后 Err | 相符 |
| 判据 7 冲突 `[1,2]`、重复 `redundant=[2]`、全固定 `conflicting=[0]`、`max_residual=12.5/10` | 探针实测 `[1,2] / [2] / 12.5`，全固定冲突用例绿 | 相符 |
| 判据 8 capability 1 passed、golden 11 passed、lang check exit 0 | 全一致 | 相符 |
| §3 proven-red 4 条修复前红 / 修复后绿 | 4 组破坏性回退复现同一批失败文本与数值 | 相符（证据为真） |
| §4 `+1272 / −217`（635 → 1690 行） | `git diff --numstat` = 1272 / 217；文件 1690 行 | 相符 |
| `fixed = 5 / resolved = 16 / not_covered = 0` | 5 个缺陷（弧死代码、重复约束假收敛、行 ID panic、点 ID panic、全固定几何空矩阵 SVD panic）各有红→绿实证；16 条计划动作逐条可见；`not_covered` 仅剩「弧-弧内切」这一 `§5` 已披露的口径 | **名实相符**（没有把 resolved 混进 fixed） |

**偏差（仅 1 处，证据附件而非正文）**：`proven_red.json` 的 `post_fix_verification` 写
`5 + 15 + 4 = 24 passed`、`notes` 写 `wp201_constraints（15 条）`，并把日志指向 `math_full.log`；
实际是 **25 = 5 + 16 + 4**、16 条、日志名为 `math_full4.log`。`REPORT.md` 正文数字（25 / 16）是对的，
JSON 是早期快照未同步 → 属证据卫生问题，不影响任何判据成立（详见 §E-4）。

**§5 三条口径待决是否影响判据**：均**不阻塞**。
① `Angle` 有符号 `(-180,180]`：探针实测 `angle_deg = -90` 收敛到 -90.000000°，定义与实现一致，只是与
DSL 词法约定需在 20.2 对齐；② `TangentArcArc` 仅外切：计划未要求内切，且已在 §5 显式披露；
③ `add_arc` 默认自由半径：仓库内无外部 `add_arc` 调用者，改动只影响新弧的 dof 口径，且 proven-red
用例正是建立在该语义上。

---

## E. 问题清单（逐条：文件:行号 + 为什么是问题 + 是否阻塞）

1. **假阳性「过约束」：零雅可比行被当作冗余** — `crates/aether-math/src/sketch_solver.rs:462-465`（零行入
   `dependent_rows`）+ `:1504-1521`（冗余非空即 `OverConstrained`）。
   复现（探针）：固定基准线 `(0,0)-(10,0)` 上加一条已满足的 `Horizontal`（其雅可比行恒为 0），再放一个
   独立自由点用 `FixX/FixY` 钉死 → 返回 `OverConstrained, dof=0, redundant=[0], max_res=0`；实际完全一致、
   毫无过定义。为什么是问题：WP-20.1 的主题是「不许假收敛」，这里变成了**反方向的假冲突**；而 WP-20.2
   计划「拒绝过约束草图」，一旦把 status 变成硬失败，含基准线的合法草图会被判死。
   建议：零范数行且 `|residual| <= tol` 时不计入冗余（或单列 `satisfied/reference` 分类）。**不阻塞**（当前
   `aether-lang` 忽略 status，实测无功能回归）。

2. **「不收敛」与「冲突」混淆** — `sketch_solver.rs:1491-1502`（冲突只按 `|residual| > tol` 判定）。
   复现（探针）：一个完全可解的一致草图，`solve(1, 1e-12)` → `OverConstrained, conflicting=[0,1],
   max_res=0.0043, iters=1`。为什么是问题：`iterations == max_iters` 才代表没解完，此时把约束标成
   「冲突」会误导上层（同样影响 WP-20.2 的拒绝逻辑）。建议：`iters == max_iters` 时不置
   `conflicting_constraints`（或加 `NotConverged` 状态 / 文档明确该字段语义）。**不阻塞**。

3. **`add_spline` 的 `degree + 1` 在 debug 下溢出 panic** — `sketch_solver.rs:573-588`（实测
   `usize::MAX` → `panicked at sketch_solver.rs:579: attempt to add with overflow`），`validate()` `:676`
   同一写法。为什么是问题：这是公开 API 的**非 ID 数值输入**，与「不 panic」的目标有出入（release 下回绕）。
   建议 `degree.checked_add(1)` 或先判 `degree >= ids.len()`。**不阻塞**（DSL 不产生该输入）。

4. **证据附件数字/路径陈旧** — `docs/evidence/waves/WP-20.1/proven_red.json:53-59`：`5+15+4=24`、
   `wp201_constraints（15 条）`、`math_full.log`（不存在）。为什么是问题：本 WP 的全部价值在证据可信度，
   附件与实测不符会污染后续审计。建议一行修正并注明为早期快照。**不阻塞**（`REPORT.md` 与日志正文均正确）。

5. **半径回写钳制与残差不闭合** — `sketch_solver.rs:852`（圆）、`:861`（弧）：`value.abs().max(1e-6)`
   在 `max_residual` 已按未钳制变量算完之后执行；负半径变量被静默翻正，返回几何与报告的残差可能不是
   同一个点。建议钳制进入变量域（或在钳制后重算残差）。**不阻塞**（现有用例不触发；影响是报告精度而非判据）。

---

## F. 审查用测试计数（我亲手跑出）

```
cargo test -j 1 -p aether-math
  lib(unittests)       5 passed / 0 failed / 0 ignored
  wp201_constraints   16 passed / 0 failed / 0 ignored
  wp201_proven_red     4 passed / 0 failed / 0 ignored
  Doc-tests            0 passed / 0 failed
  合计                25 passed / 0 failed / 0 ignored
cargo test -p aether-app --test capability_boundary_eval   1 passed / 0 failed
cargo test -p aether-app --test golden_cad_benchmarks     11 passed / 0 failed
```

破坏性验证共 4 组，全部红→绿复现，还原后 `git status --short` 为空（临时探针文件已删除，未入库）。

---

## G. 签发

**可信（准予合并）**。写域无越界、既有断言零改动、20 条新用例均打在核心逻辑上、4 组破坏性验证均能
复现基线红并还原为绿、8 条完成判据全部由我现场复跑证实；§E 的 5 条问题全部**不阻塞**，其中 §E-1、
§E-2 建议在 WP-20.2（把 status 变成硬拒绝）开工前由 Lead 裁定语义。
