# WP-20.2 独立审查报告 · `.aether` 草图语言修复 / AST 完整 Span / 纯 Rust `solve_sketch_json`

- 审查代理：`review-20-2`（独立无记忆审查，未参与实现；只认代码、`git diff` 与现场命令实测输出）
- 现场：工作树 `.worktrees/wp-20-2`，分支 `task/wp-20-2`，被审 HEAD **`8ee3a8b`**（代码提交 `20e84ca`）
- 基线：**`e00604f`**（以分支尖为准，非派单书写的 `master @ 4198d10`）
- 环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/wp-20-2`、`RUST_TEST_THREADS=1`、`cargo -j 1`（clippy `-j 2`）、debug 构建
- 审查方式：基线行为在**独立 detached worktree**（`e00604f`，独立 `CARGO_TARGET_DIR`）中复现，未污染被审树；三组破坏性验证逐组打补丁→跑红→`git checkout --` 还原→复绿

## 结论

**可信。**

- 三条完成判据（环状截面精确、过约束/不收敛可分、`solve_sketch_json` < 10 ms）**现场全部实测成立**，数值与报告一致。
- 基线"谎言"是**真的**：`80000.0 mm³` 在基线独立 worktree 中亲手复现，不是转述。
- 精确性不是"容差够宽"：把圆轮廓改回弦化近似后，环域用例相对误差 **8.159e-4**，远超 1e-9 判据 → 1e-9 有真实判别力。
- 既有断言零放宽（13 个基线测试文件 assert 计数逐一相同、无 `#[ignore]`）、既有 46 条原样通过。
- 三组破坏性验证均"红 → 还原 → 绿"，每组后 `git status --short` 干净。

**遗留（均不阻塞技术验收，需 Lead 知悉）**：1 处写域越界（`lib.rs` +1 行，技术必需、报告已披露，需追认）；REPORT §6 索引两处数字陈旧；1 项行为变更（未知草图语句报错）无回归用例钉住。

---

## 1. 写域与红线（对应派单第 2 节）

### 1.1 变更文件清单

```
$ git diff --name-only e00604f..HEAD
crates/aether-lang/src/ast.rs
crates/aether-lang/src/evaluator.rs
crates/aether-lang/src/lib.rs          ← 不在允许写域内
crates/aether-lang/src/parser.rs
crates/aether-lang/src/sketch.rs
crates/aether-lang/tests/wp202_acceptance.rs
crates/aether-lang/tests/wp202_proven_red.rs
docs/evidence/waves/WP-20.2/**         （19 个证据/报告文件）
```

判定：**有越界，1 处** —— `crates/aether-lang/src/lib.rs`。计划 `docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md:247` 的写域原文为
`crates/aether-lang/src/{ast.rs, parser.rs, evaluator.rs, sketch.rs}`，**不含 `lib.rs`**；派单允许列表同样不含。

实际改动仅一行：

```diff
+pub mod sketch;
```

性质判断：**技术必需**（新模块不注册则 `aether_lang::sketch` 无法被引用，验收套件无法编译），**已在 REPORT §4.1 表格中如实列出**（未隐瞒），且不构成任何行为/契约改动。**不阻塞**，但按契约需 Lead 追认写域豁免（否则字面上属越界）。

### 1.2 红线文件零改动（逐一实测）

| 目标 | 命令 | 结果 |
|---|---|---|
| `lexer.rs` / `rewriter.rs` / `tolerance.rs` | `git diff --name-only e00604f..HEAD -- <三文件>` | **空**（零改动） |
| `aether-math` | `git diff --name-only e00604f..HEAD -- crates/aether-math/` | **空**（零改动） |
| `Cargo.toml` / `Cargo.lock` | `git diff --name-only e00604f..HEAD -- '*/Cargo.toml' 'Cargo.toml' 'Cargo.lock'` | **空**（零改动） |

### 1.3 既有断言零放宽

```
$ git diff e00604f..HEAD | grep -nE "^\-.*(assert|EPS|tol|1e-)"
423:-        let _res = solver.solve(30, 1e-9);
```

全量 diff 中**唯一**被删除的匹配行是 `evaluator.rs` 里那句把求解状态丢掉的
`let _res = solver.solve(30, 1e-9);` —— 它**正是被审缺陷本身**，不是断言，删除是修复目标。

逐文件 assert 计数（基线 vs HEAD，13 个既有测试文件全部逐一相同）：

```
wp_d2_assembly_dsl 25/25   wp_d2_single_part_guard 9/9    wp_i1_regression 11/11
wp_i8_gear_dsl 10/10       wp_k2_local_selectors 37/37     wp_k6_transforms 46/46
wp_k6_transforms_contract 10/10  wp_k7_surface_dsl 7/7     wp_k8_nurbs_dsl 10/10
wp_s11_multi_body_export 4/4     wp_s2_fake_features 1/1   wp_s4_invariants 66/66
wp_s6_param_validation 26/26
```

`git diff --name-only e00604f..HEAD -- crates/aether-lang/tests/` 只列出两个**新增**文件，
13 个既有测试文件**字节未动**。

```
$ grep -rn "#\[ignore\]" crates/aether-lang/tests/    → 空
$ grep -rn "#\[ignore\]" crates/aether-lang/src/      → 空
```

既有测试数量对得上：全量 91 = lib 24 + `wp202_acceptance` 15 + `wp202_proven_red` 6 + **既有 integration 46** + doctests 0。

### 1.4 行为变更是否只影响"缺 section"

读 `evaluator.rs::resolve_section`（`crates/aether-lang/src/evaluator.rs:1425-1531`）+ 现场探针实测：

| 输入 | 基线 | HEAD | 判定 |
|---|---|---|---|
| `extrude(distance = 10mm)`（无 section） | **80000.0** | **Err** | 授权变更 ✓ |
| `extrude(width = 30mm, distance = 10mm)`（只给一半） | 100×…混用 | **Err** | 同属"被删默认值"，预期内 |
| `extrude(width = 30mm, depth = 20mm, distance = 10mm)` | Ok 6000 | **Ok 6000.0** | 正常路径未误伤 ✓ |
| `extrude(sketch = ring, distance = 10mm)` | n/a | **Ok 50265.48245743661** | 有 section 正常 ✓ |
| `extrude(sketch = ring)`（缺 `distance`） | n/a | **Ok 251327.41**（distance 默认 50 仍在） | 未过度拒绝 ✓ |
| `extrude(sketch = ring, width = 30mm, distance = 10mm)` | n/a | **Ok 50265.48**（width 被忽略，不报错） | 未误伤 ✓ |
| `revolve(inner_radius, outer_radius)`（缺 height） | 默认 40 | **Err** | 授权变更 ✓ |
| `sweep(sketch = sq, length = 30mm)` | n/a | **Ok 1751.30** | 有 section 正常 ✓ |

结论：**只影响"缺 section / 显式矩形参数不全"这一种情形**；凡是有 `sketch=` 的调用路径完全不受影响，也没有把"有 section 但别的参数不全"一律判错。`distance`（默认 50）/ `angle`（360）/ `length`（80）等**非 section** 的旧默认值仍保留，属本 WP 范围外，未擅自扩大改动面。

**审计脚本复核（我自己跑，未采信报告）**：

```
$ python docs/evidence/waves/WP-20.2/check_no_implicit_section.py
checked files=130 op-calls=392 missing-section=0
RESULT: PASS
```

报告 §5.4 的 `130 文件 / 392 处 / 0 依赖` **逐字复现**。

脚本覆盖面之外，我补扫了仓库里**被排除的 14 个 `.aether`**（`docs/challenge_exam/models/*`，脚本只扫 `docs/evidence/**` 与 `tools/gate_s/cases/*.json`）：
**`files=14 op-calls=37 missing-section=0`** —— 覆盖缺口不影响结论。
Rust 侧 `extrude(` 调用点（`aether-app` 各测试、`aether-decompiler/src/codegen.rs:222`、`rewriter.rs` 夹具）全部为显式 `width`+`depth`。

---

## 2. 根因与"自证性"破除（对应派单第 3 节）

### 2.1 基线 `80000.0` 在独立环境复现（非编造）

做法：`git worktree add --detach /g/newcad/.review-base-e00604f e00604f`，独立 `CARGO_TARGET_DIR=G:/newcad/target/wt/review-base`，把 `tests/wp202_proven_red.rs` 拷入、**不改任何 `src`**（基线无 `sketch.rs`，该文件只用基线已有 API）。

```
$ cargo test -j 1 -p aether-lang --test wp202_proven_red     → exit 101
test result: FAILED. 0 passed; 6 failed; 0 ignored
```

六条 panic 原文（**我自己的基线跑**）：

```
extrude_without_a_section_does_not_invent_a_100x80_rectangle:
  extrude without a section must be refused: 80000.0                 ← 100×80×10
over_constrained_sketch_is_refused:
  an over-constrained sketch must not be extruded: 1750.0
sketch_coordinate_units_are_not_dropped:
  1in x 1in x 1in square: got 25.400000000000 vs expected 16387.063999999998 (rel 9.984e-1)
negative_constraint_scalar_keeps_its_sign:
  assertion `left == right` failed: ... left: 30.0
circle_and_hole_section_reaches_the_kernel:
  a circle + inner circle section must extrude: "Undefined parameter or solid reference 'ring'"
at_param_bound_expression_is_not_ignored:
  a declared @param(min = …) expression must mark the bound as declared
```

与 `docs/evidence/waves/WP-20.2/proven_red_run1.log` 的数值**完全一致**（`80000.0` / `1750.0` / `30.0` / `25.4 vs 16387.064`），该证据文件不是编造。

修后同一套件（被审树）：`cargo test -j 1 -p aether-lang --test wp202_proven_red` → **exit 0，6 passed / 0 failed**。

> 附注（证据版本漂移，非阻塞）：`proven_red_run1.log` 里的 panic 行号为 `132/193/152/103/215/49`，我复跑为 `131/192/151/102/214/48`——恒差 1 行，说明该日志产生时测试文件与最终提交版本差一行；**数值与结论不受影响**。

### 2.2 环状截面"真精确"而非"容差混过"

- 现场实测（`--nocapture`）：

```
annulus: sketch=50265.482457436607  exact_analytic=50265.482457436694  rel=1.737e-15
         kernel_sub=50265.482457436607 (rel=1.737e-15)
         revolve=50265.482457436687    (rel=1.448e-16)
         sketch-vs-sub rel=0.000e0     sketch-vs-revolve rel=1.592e-15
```

与报告 §2 的 `1.737e-15` **逐位一致**。用例容差 `1e-9`（`wp202_acceptance.rs:74`），余量 6 个数量级。

- **判别力自证（破坏组 2）**：把 `extrude_section` 的 `SketchLoop::Circle` 分支由
  `kernel.create_cylinder(...)`（`evaluator.rs:1593`）改为 `kernel.extrude_polygon(&loop_.polygon(), ...)`（即 0.05 mm 矢高的弦化多边形），结果：

```
$ cargo test ... sketch_circle_with_hole_extrudes_exact_annulus   → exit 101
annulus volume: got 50224.468882232598844 vs expected 50265.482457436693949
                (relative 8.159e-4 > 1.0e-9)
```

误差 **8.159e-4**，正落在派单预测的 `1e-4 ~ 4e-3` 量级。**结论：1e-9 不是宽到能藏住折线近似的容差，该用例有真实判别力。**

### 2.3 三态可分：`NotConverged` vs `OverConstrained`

我构造"**迭代耗尽但无冲突**"的同一草图（可满足，仅把预算设为 0），与真冲突草图对比（临时探针，跑完即删）：

```json
converged        : {"status":"converged","iterations":3,"max_residual":3.55e-14,
                    "conflicting_constraints":[], "points":[a(0,0),b(40.000000000000036, ~0)]}
exhausted(0 迭代): {"status":"not_converged","iterations":0,"max_residual":27.63,
                    "conflicting_constraints":[],
                    "error":"the sketch did not converge in 0 iterations ...; nothing proves a
                             conflict, so raise max_iterations"}
over             : {"status":"over_constrained","iterations":30,"dof":3,
                    "conflicting_constraints":[0,1],
                    "error":"the sketch is over-constrained: constraints [0, 1] contradict ..."}
```

- 两态在 JSON 层**完全分开**：状态串不同、`conflicting_constraints` 一个空一个 `[0,1]`、文案一个说"raise max_iterations"一个说"contradict"。
- **求值层没有把它们合并**：`crates/aether-lang/src/sketch.rs:578-587` 的 `unusable_reason` 分别生成 over-constrained / did-not-converge 两条互斥文案，且 `NotConverged` 文案显式写明"is a convergence failure rather than an over-constrained sketch"。
- `sketch_overconstrained_fails_loudly`（`wp202_acceptance.rs:179`）同时反向断言"over-constrained 消息**不含** did not converge"，防止回流。

> 覆盖边界（如实记录）：DSL 层没有暴露 `max_iterations` 旋钮（`DEFAULT_MAX_ITERATIONS = 30`），因此"迭代耗尽"这一态只能经 `solve_sketch_json` 路径实测；求值层的 `NotConverged` 分支存在但难以从 DSL 触发。这不影响"两态未被合并"的结论。

### 2.4 AST Span 是真跨度，不是 `0..0` 或整文件

现场打印 5 个节点（含派单要求的 3 个）及其源码切片：

```
[sketch block]        103..226  end>start=true  "sketch plate {\n    point p0 … \n}"
[sketch item[1] point p1] 149..173  end>start=true  "point p1 = [width, 0.0];"
[sketch item[3] distance] 199..224  end>start=true  "distance(p0, p1, 31.5mm);"
[pipeline]            227..334  end>start=true  "let body = extrude(sketch = plate, distance = 5.0mm)\n    |> fillet(…);"
[pipeline step[0]]    238..279  end>start=true  "extrude(sketch = plate, distance = 5.0mm)"
[pmi @note]            81..102  end>start=true  "@note(author = \"qa\");"
```

抽样 3 个（`point p1` / `distance(...)` / pipeline）**切片与该节点文本逐字相同**，且全部满足 `end > start`、`end < source.len()`（不是整文件）。判定：**精确，非假。**

### 2.5 `solve_sketch_json` 的 `< 10 ms` 是真测硬门

- **判据是 assert 不是注释**：`wp202_acceptance.rs:274` `let budget_ms = 10.0;` → `:297-302` `assert!(*ms < budget_ms, ...)`，5 个命名样本（cold / warm-1 / warm-n / warm-n / constrained）+ 1 个约束样本**逐个断言**。
- **不是桩/缓存**：`sketch.rs:1379` `solve_sketch_json` → `parse_request` → `solve_sketch_items` → `PlanarSketchSolver`，无缓存、无短路。
- **真实求解的实证**：探针里 `distance(a,b)=40 + horizontal(l0)` 的请求返回 `iterations=3`、`max_residual=3.55e-14`，且点 `b` 由输入 `(12,3)` 被求到 `(40.000000000000036, 2.7e-16)` —— 满足距离 40 且水平，`dof=0`。这不是回显请求。
- **我的 3 次独立实测**（debug 构建，与报告同口径）：

```
run1: cold 0.3771  warm 0.1639/0.1557/0.1572/0.1577  constrained 0.0816
run2: cold 0.3790  warm 0.1919/0.1683/0.1605/0.1602  constrained 0.0850
run3: cold 0.4702  warm 0.1699/0.1530/0.1513/0.1510  constrained 0.0792
```

冷 0.377–0.470 ms、热 0.151–0.192 ms，全部远低于 10 ms（约 20–60 倍余量）。报告给的 `cold 0.345–0.608 / warm 0.149–0.185` 与我的量级一致，热态上界我实测略高（0.192 vs 0.185）——同一机器不同时段的正常波动，不构成不实陈述。

---

## 3. 破坏性验证（对应派单第 4 节，亲手做，逐组贴退出码）

每组：打补丁 → 跑对应用例 → 记录退出码与失败原文 → `git checkout -- <file>` 还原 → `git status --short` 为空 → 复绿。

### 组 1 · 恢复 `extrude` 的 `width=100 / depth=80` 默认值

补丁（`evaluator.rs::resolve_section`）：

```rust
// DESTRUCTIVE REVIEW PATCH 1: restore the implicit 100 x 80 rectangle.
let w = positive_dimension("extrude", "width", if has("width") { scalar("width")? } else { 100.0 })?;
let d = positive_dimension("extrude", "depth", if has("depth") { scalar("depth")? } else { 80.0 })?;
```

```
$ cargo test -j 1 -p aether-lang --test wp202_proven_red extrude_without_a_section
test extrude_without_a_section_does_not_invent_a_100x80_rectangle ... FAILED
  panicked at tests/wp202_proven_red.rs:151:38:
  extrude without a section must be refused: 80000.0
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 5 filtered out
[D1 EXIT=101]
```

还原后：`git status --short` 空；`wp202_proven_red` → **6 passed / 0 failed, exit 0**。

### 组 2 · 圆轮廓改回弦化/多边形近似

补丁（`evaluator.rs:1593`）：`kernel.create_cylinder(...)` → `kernel.extrude_polygon(&loop_.polygon(), origin, normal, distance, draft_deg, tag)`。

```
$ cargo test -j 1 -p aether-lang --test wp202_acceptance sketch_circle_with_hole_extrudes_exact_annulus
  panicked at tests/wp202_acceptance.rs:41:5:
  annulus volume: got 50224.468882232598844 vs expected 50265.482457436693949
                  (relative 8.159e-4 > 1.0e-9)
test result: FAILED. 0 passed; 1 failed
[D2 EXIT=101]
```

还原后：`git status --short` 空；`wp202_acceptance` → **15 passed / 0 failed, exit 0**。

### 组 3 · 去掉"圆 + draft"的拒绝分支

补丁（删除 `evaluator.rs:1578-1586` 的 `if draft_deg.abs() > 1e-12 { return Err(...) }` 整块）。

```
$ cargo test -j 1 -p aether-lang --test wp202_acceptance drafted_circular_contour_is_refused_not_faked
  panicked at tests/wp202_acceptance.rs:730:10:
  a drafted circular extrusion must be refused, never built as a cone or a prism:
  EvaluationReport { snapshots: [ConstructiveS… ] }        ← 竟然建出了实体
test result: FAILED. 0 passed; 1 failed
[D3_TEST_EXIT=101]
```

还原后：`git status --short` 空；该用例 → **1 passed, exit 0**；整套 → **15 passed / 0 failed**。

**三组结论**：判据全部具备"红 → 绿"可复现性；三组还原后 `git status --short` 均为空（`git diff --stat HEAD` 亦为空）。

---

## 4. 现场复跑（对应派单第 5 节）

```
$ cargo fmt --all -- --check                                  → FMT_EXIT=0        （无 diff）
$ cargo clippy -j 2 -p aether-lang --all-targets -- -D warnings → CLIPPY_EXIT=0     （Finished，0 warning/0 error）
$ cargo test -j 1 -p aether-lang                              → 91 passed / 0 failed
      lib 24 · wp202_acceptance 15 · wp202_proven_red 6 · 既有 integration 46 · doctests 0
$ cargo check -j 1 -p aether-app -p aether-mcp                → CHECK_EXIT=0      （仅 aether-kernel-occt 两条 build-script 提示，无 rustc 告警）
$ cargo test -j 1 -p aether-app --test golden_cad_benchmarks   → 11 passed / 0 failed
```

| 项 | 我的实测 | 实现方声称 | 一致 |
|---|---|---|---|
| `aether-lang` 全量 | 91 / 0 / 0 ignored | 91 / 0 / 0 ignored | ✅ |
| 环域 rel | 1.737e-15 | 1.737e-15 | ✅ |
| `solve_sketch_json` | 冷 0.377–0.470 / 热 0.151–0.192 ms | 冷 0.356 / 热 0.148–0.186 ms | ✅（同量级） |
| 三数 | 7 / 6 / 1（见 §5） | 7 / 6 / 1 | ✅（口径见 §5 问题 5） |
| `extrude/revolve/sweep` 缺 section | 均 `Err` | 均 `Err` | ✅ |
| 隐式默认值审计 | 130 文件 / 392 处 / 0 依赖 | 130 / 392 / 0 | ✅ 逐字复现 |
| `aether-app`/`aether-mcp` | 编译 exit 0，零改动 | 同 | ✅ |

---

## 5. REPORT 诚实性（对应派单第 6 节）

对照 `docs/evidence/waves/WP-20.2/REPORT.md`：

**(a) 三数 `7 / 6 / 1` —— 基本名实相符，`not_covered` 口径需 Lead 认可。**

- `fixed = 7`：7 条缺陷**均为真实代码缺陷**，我用基线独立 worktree 亲验了其中 6 条（丢单位 / 丢负号 / `@param` 丢表达式 / 100×80 / 圆孔轮廓缺失 / 求解状态被丢），第 7 条（未知草图语句被吞）经探针确认真实存在：
  `Syntax error at 4:5: unknown sketch statement 'lnie' …`。
  但第 7 条**没有任何回归用例钉住**（见问题 6）。
- `resolved = 6`、`not_covered = 1`（圆 + `draft≠0` → 路由 WP-22.1）：**唯一的 `not_covered` 确实是 draft 那一条**，且确由 `drafted_circular_contour_is_refused_not_faked` 钉死、确路由 WP-22.1。✅
- 需注意的口径分歧（非阻塞）：同一份 `sketch.rs` 还对 `revolve` 的圆轮廓/带孔轮廓、`sweep` 的圆轮廓/带孔轮廓显式报 `Err`（`evaluator.rs:2669-2671, 2702-2704` 等）。报告把它们放在 §5.2「能力边界」而不计入 `not_covered`。若按"显式拒绝 = 未覆盖能力"的字面口径，`not_covered` 应为 5 而非 1。**这不影响 draft 那一条的诚实性，但计数口径应由 Lead 定。**

**(b) §4 是否写明公开 API 变更与"既有调用方零改动"依据 —— 是。**

§4.2 完整列出新增的 `aether_lang::sketch` 公开面（含 `solve_sketch_json` 的请求/响应契约、`ok` 语义），并单列 5 条"行为/语义变更（调用方需要知道）"；§4.2 第 2/3 条给出"下游读 `SketchItemAst` 的字段改为 `..` 解构 / 实测无下游读取"的依据，且该依据与我实测的 `cargo check -p aether-app -p aether-mcp` **exit 0** 一致。§4.3 明确"既有测试一条未删、未 `#[ignore]`、未放宽容差"，与 §1.3 的计数复核一致。

**(c) 计时口径是否标注 debug 构建 —— 是。**

§4.1b 专节写明："样本全部来自 **debug 构建**（`profile = dev/test`，未做 release 优化）……判据 `< 10 ms` 用 debug 数字达标是更强的证据"。我复跑确为 debug 产物（`target/wt/wp-20-2\debug\deps\…`），口径标注属实。

**(d) 发现的不实/陈旧之处**：见问题 2、3、4、5（均为文档层面，不涉及行为声明）。

---

## 6. 问题清单（文件:行号 + 是否阻塞）

| # | 位置 | 问题 | 阻塞 |
|---|---|---|---|
| 1 | `crates/aether-lang/src/lib.rs:6` | 新增 `pub mod sketch;`，**不在计划写域**（`PLAN_V3:247` 与派单允许列表均不含 `lib.rs`）；技术上不可回避，报告 §4.1 已如实列出 | **否**（需 Lead 追认写域豁免） |
| 2 | `docs/evidence/waves/WP-20.2/REPORT.md:184` | §6 索引写 "`lang_full.log` \| 90 passed"，实测与日志本身均为 **91**（§2 表亦写 91）；索引陈旧 | 否 |
| 3 | `REPORT.md:180` | §6 索引写 "`acceptance_after.log` \| **14** passed"，该日志实为 **15 passed**（新增 draft 用例后未刷新索引） | 否 |
| 4 | `REPORT.md:5` vs `:89` / `:97` | §1 头部声称"写域：…（无越界）"，§4.1 标题又称"改动文件（**全部在写域内**）"，但同一表格 `:97` 列出 `lib.rs`；标题与事实自相矛盾（内容已披露，仅措辞不实） | 否 |
| 5 | `REPORT.md:16` | "计划 WP-20.2 的动作为 **6 条**"，紧接的表格列了 **7** 行；`PLAN_V3:248` 原文为 5 个分号项（或拆开 7 项），计数口径未统一 | 否 |
| 6 | `crates/aether-lang/src/parser.rs:833` | `fixed=7` 中的第 7 条"未知草图语句改为编译错误"**无任何回归用例**（`proven_red`/`acceptance` 均未覆盖 `lnie` 场景）。这正是本 WP 在判据 10 对 draft 拒绝提出的"未钉死的拒绝会被下次重构改掉"标准，对本条未自适用 | 否（行为实测正确） |
| 7 | `crates/aether-lang/tests/wp202_acceptance.rs:801-807` | drafted **多边形**只断言 `volume > 0 && is_watertight`，注释却称"must build a real frustum"；未校验锥台解析体积，证据强度弱于文字 | 否 |
| 8 | `crates/aether-lang/tests/wp202_acceptance.rs:706-709` | `solver_statuses_stay_distinguishable` 仅对枚举变体做 `assert_ne!`，属同义反复（变体天然互异）；真正的分离证据在 `:226-256` 与 `sketch.rs:578-587`。用例名大于内容 | 否 |
| 9 | `docs/evidence/waves/WP-20.2/proven_red_run1.log` | panic 行号较当前测试文件恒差 1 行，说明日志产生时文件与提交版本不同（数值完全一致） | 否 |

**阻塞项：0 条。**

---

## 7. 我跑出的计数（汇总）

```
写域            : 变更 26 个文件；越界 1 处（lib.rs +1 行）
红线            : lexer.rs / rewriter.rs / tolerance.rs / aether-math / Cargo.* 全部零改动
既有断言        : 13 个测试文件 assert 计数逐一相同（0 处放宽）；#[ignore] 0 条
基线 proven-red : 0 passed / 6 failed（exit 101），80000.0 / 1750.0 / 30.0 / 25.4 vs 16387.064 全复现
修后 proven-red : 6 passed / 0 failed（exit 0）
环域 rel        : 1.737e-15（判据 1e-9）；弦化后 8.159e-4 → 用例变红
三态            : converged(iter 3, res 3.55e-14) / not_converged(conflicting []) / over_constrained([0,1]) 三分
AST Span        : 抽样 5 个（含要求的 3 个）全部 end>start 且切片逐字相符
solve_sketch_json: 3 次独立运行，冷 0.377–0.470 ms、热 0.151–0.192 ms（debug，判据 <10 ms 为硬 assert）
破坏性验证      : 3 组，均 exit 101 红 → 还原 → 绿；每组后 git status 干净
隐式默认值审计  : 130 文件 / 392 调用 / 0 依赖（PASS）；另补扫 14 文件 / 37 调用 / 0 依赖
现场门禁        : fmt=0 clippy=0 lang=91/0 check(app+mcp)=0 golden=11/0
```

---

## 8. 签发

- 审查结论：**可信**（附带 1 项待 Lead 追认：`lib.rs` 一行写域豁免；9 项非阻塞问题见 §6）
- 本报告由独立审查代理 `review-20-2` 依据现场实测输出签署；所有数值均可由 §1–§4 的命令原样复跑。

---

## 核销（closure）

收口提交：**`bbca98e`**（`test(wp-20.2): pin the unknown-statement refusal and the drafted frustum closed form`），本工作树 HEAD。核销对象为原报告 §6 问题 2、3、7、以及"缺陷⑦无用例钉住"这一条。原件 §1–§8 **未改动**（本机 `git diff 15810c0..HEAD` 对 REVIEW.md 无改动）。

### C1 · `drafted_circular_contour_is_refused_not_faked` 的棱台闭式 —— 已核销

命令与实测（我自己跑）：

```
$ cargo test -j 1 -p aether-lang --test wp202_acceptance \
      drafted_circular_contour_is_refused_not_faked -- --nocapture      → DRAFT_EXIT=0
drafted frustum: measured=3861.942868888871 analytic=3861.942868888870 rel=1.178e-16
                 (inset=0.349207695, top_side=19.301584610, prism=4000.000)
```

**闭式不是我照抄的**——按 `V = h/3·(A_bot + A_top + √(A_bot·A_top))`、`inset = h·tan(2°)`、`top_side = a − 2·inset` 独立复算（`a=20, h=10, θ=2°`）：

```
inset      = 0.349207694917477
top_side   = 19.301584610165044      (用例打印 19.301584610 ✓)
V_frustum  = 3861.942868888870180
V_prism    = 4000.000                (用例断言 |Δ| > 1，排除"draft 被丢")
V_bisector = 3902.042121780461912    (≠ 3861.94，排除旧的角平分线 inset 缺陷)
```

结论：`3861.94…` **与我独立算出的闭式一致**（analytic 位逐位相同；measured 高 1 ULP，相对偏差 2.4e-16，即 `rel = 1.178e-16` 本身是浮点舍入而非模型误差）。判据阈值是 **1e-9**（`wp202_acceptance.rs:821-826`），实测 1.178e-16 留 7 个数量级余量；两个错误替代模型（棱柱、角平分线 inset）分别偏离 3.6% 与 1.04%，都被 1e-9 排掉。原报告问题 7（"只断言 volume>0 && watertight"）**关闭**。

### C2 · `250 mm³` 对照确实在同一用例内 —— 已核销

`crates/aether-lang/tests/wp202_acceptance.rs:853` 起为同一个 `#[test] fn unknown_sketch_statement_is_refused_with_a_suggestion`，其函数体内部依次为：

- `:866-870` 断言 `diagnostic.message` 含 `unknown sketch statement 'lnie'`；
- `:871-875` 断言 `diagnostic.suggestion` 含 `Supported:`，`:876-907` 逐个校验 **24** 个关键字（point/line/circle/arc/horizontal/vertical/parallel/perpendicular/coincident/distance/dist_line/tangent/symmetric/angle/equal_length/equal_radius/concentric/midpoint/point_on_circle/point_on_line/fix_x/fix_y/tangent_arc_line/tangent_arc_arc）；
- `:909-913` 断言 `evaluate(typo)` 的错误含 `parse error`（无 AST → 无实体）；
- **`:916` `let fixed = r#"…"#`（同草图去掉 `lnie`、补 `line l0`）与 `:929` `assert_rel(volume(fixed), 0.5*10.0*10.0*5.0, 1e-12, …)` 就在同一函数体内** —— 即 `250 mm³` 是**同一用例**里的正对照，不是另一条用例。

因此"把所有草图都拒掉也能让报错用例变绿"这条假阳性路径被堵死：拒掉一切会使 `:929` 的正对照失败。另 `:936-943` 还有一条"声明式实体种类块 `sketch s { line, arc }` 仍可解析"的旁证。原报告"缺陷⑦ 无回归用例"这一条**关闭**；`fixed = 7` 自此 7 条全部有用例支撑。

```
$ cargo test ... unknown_sketch_statement_is_refused_with_a_suggestion   → UNKNOWN_EXIT=0, 1 passed
```

### C3 · 总数 92 且未以删/弱化旧断言换取 —— 已核销

```
$ cargo test -j 1 -p aether-lang            → LANG_EXIT=0
TOTAL: 92 passed 0 failed 0 ignored
  lib 24 · wp202_acceptance 16 · wp202_proven_red 6 · 既有 integration 46 · doctests 0
```

```
$ git diff 15810c0..HEAD | grep -nE "^\-.*assert"     → 无匹配（grep exit 1）
$ git diff --name-only 15810c0..HEAD
crates/aether-lang/tests/wp202_acceptance.rs          （+141 行，纯新增用例与替换弱断言）
docs/evidence/waves/WP-20.2/{REPORT.md, acceptance_after.log,
  acceptance_measurements.log, clippy.log, downstream_golden.log, lang_full.log,
  proven_red_after.log}
```

- 删除行中**不含任何 `assert`**；唯一命中的删除行是 REPORT 的"写域"说明句（含 `tolerance.rs` 字样），非断言。
- 唯一被替换的旧断言是原 `snapshot.volume_after_mm3 > 0.0 && snapshot.is_watertight`（弱断言），替换为 **闭式 1e-9 + 防棱柱 >1 + `is_watertight`** 三条，属**加强**而非放宽。
- 既有 46 条测试文件仍零改动，`#[ignore]` 仍为 0。

### C4 · 附带核对（REPORT 订正）

`REPORT.md:40` 与 §6 索引已改为 **92 / 16**（`:183` `acceptance_after.log` 16 passed、`:187` `lang_full.log` 92 passed），并新增 `acceptance_measurements.log`（`:193`），其内容与我实测数值逐字一致（`measured=3861.942868888871 analytic=3861.942868888870 rel=1.178e-16`）。原报告问题 **2、3**（§6 索引陈旧）**关闭**。

仍开放（不影响本次核销）：原 §6 问题 **4**（§4.1 标题措辞）、**5**（动作计数口径）、**8**（`solver_statuses_stay_distinguishable` 仅 `assert_ne!`）、**9**（`proven_red_run1.log` 行号漂移）；问题 **1**（`lib.rs` 一行写域豁免）仍待 Lead 追认。

### 核销结论

两条收口**均已落地且经独立复算确认**，原结论"可信"维持不变；`fixed = 7 / resolved = 6 / not_covered = 1` 的三数中，`fixed = 7` 的证据链补齐。阻塞项仍为 **0**。
