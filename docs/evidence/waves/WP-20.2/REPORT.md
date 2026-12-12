# WP-20.2 报告 · `.aether` 草图语言修复、AST 完整 Span 与纯 Rust `solve_sketch_json`

- 交付提交：`task/wp-20-2`（首个实现提交 `20e84ca`；审查收口提交见 `git log task/wp-20-2`）
- 工作树 / 分支：`.worktrees/wp-20-2` / `task/wp-20-2`，基线 `e00604f`（`e00604f05d9dffe5477e1ca5de5512fcbd65df07`；派单书写的 `master @ 4198d10` 是本分支的**祖先**，实测分支尖为 `e00604f`，proven-red 以分支尖为准）
- 写域：`crates/aether-lang/src/{ast.rs, parser.rs, evaluator.rs, sketch.rs（新）}`、`crates/aether-lang/tests/**`、`docs/evidence/waves/WP-20.2/**`（无越界：未碰 `lexer.rs`/`rewriter.rs`/`tolerance.rs`/`aether-math`/`Cargo.*`/前端/`tools/gate_s`；`src/lib.rs` 仅加一行 `pub mod sketch;`，属机械必需，Lead 已追认豁免，见 §4.1）
- 计数（模板要求的三数）：**fixed = 7 / resolved = 6 / not_covered = 1**（审查收口：唯一的 `not_covered` 是「圆轮廓 + draft≠0 → 圆锥壳」，路由 **WP-22.1**，见 §5.1）
  - `fixed`：7 个真实代码缺陷被修（丢单位、丢负号、`@param` 表达式被丢、三处隐式矩形回退（extrude / revolve / sweep 记为 1 类）、求解器状态被丢（过约束静默）、圆/弧/内孔轮廓缺失、未知草图语句被吞）。**7 条均有回归用例钉住**——第 7 条（未知草图语句）由 `unknown_sketch_statement_is_refused_with_a_suggestion` 覆盖（审查收口补），其余 6 条即 `wp202_proven_red` 的 6 条。
  - `resolved`：计划 WP-20.2 的 6 条动作全部落地（AST Span、parser 修复、evaluator 传 env + 拒过约束、轮廓重写、`solve_sketch_json`、拒绝静默回退）。
  - `not_covered`：**1** —— 圆轮廓 + `draft ≠ 0`（真锥壳）维持显式拒绝，路由 **WP-22.1**（`BRepOffsetAPI_MakeDraft` 属其写域），拒绝行为已由 `drafted_circular_contour_is_refused_not_faked` 钉死，见 §5.1。
  - 另：**草图空轮廓 100×80 回退真实存在**（不是文档转述），实测基线 `evaluate("let b = extrude(distance = 10.0mm);")` 返回 80000.0 mm³，见 §3。

---

## 1. 做了什么（逐条对应计划 §4 动作编号）

计划 §4 的 WP-20.2 动作为 **6 条**，逐条落地。下表是 **7 行**而不是 6 行，原因是「parser 修复」这一条动作按缺陷拆成了 3 行（丢单位 / 丢负号 / `@param` 表达式），因此行号 ↔ 动作的映射是：**行 1 = 动作 1（Span）；行 2/3/4 = 动作 2（parser 修复）；行 5 = 动作 3；行 6 = 动作 4；行 7 = 动作 5**（`solve_sketch_json`）。

| # | 计划动作 | 落地方式 |
|---|---|---|
| 1 | AST 全节点补 `SourceSpan` | `SketchItemAst` 的 **每个变体**新增 `span`（本语句 `point … ;` 全跨度），并新增 `SketchItemAst::span()` 访问器；`FeaturePipeline` 新增整条 `let … ;` 的 `span`（`semi_span` 保留，既有 rewriter 不受影响）；`SketchDecl.span` 由「`sketch` 关键字」升级为「`sketch` 关键字 → 闭合 `}` 的整块」；`SurfaceDecl.span` 同样升级为整块；`PmiAnnotationDecl.span` 由属性名升级为「`@` → `)`/`;`」。所有 `Expr` 变体原本已带 span，未再改动。 |
| 2 | 修 `parser.rs` 丢单位 | 草图坐标/半径/角度改为解析成 `Expr`（保留字面量的 `PhysicalUnit`），由求值期按单位折算 mm；`circle c(p, 1in)` 现得 25.4 mm（基线得 1.0）。约束数值参数在解析期用 `normalise_sketch_scalar` 归一（长度→mm、角度→deg）；对角线/长度槽位若写了角度单位，`sketch_length` 直接报错（不再把 `1deg` 读成 1 mm）。 |
| 3 | 修 `parser.rs` 丢负号 | 约束参数改为「按 `sketch_constraint_entity_arity` 先吃掉 N 个实体名，再解析**完整表达式**做数值」：`-30.0` 现在保留符号（`scalar == Some(-30.0)`），且负长度在 `positive_length` 处显式拒绝并回显 `-30`。 |
| 4 | 修 `@param` 表达式缺失 | `@param(min/max/step = …)` 接受任意数值表达式：`eval_param_number` 先在基准单位（长度 mm / 角度 rad / 无量纲原值）折叠 `Number`(含单位换算)/`UnaryNeg`/`Ident`/`Binary`，再折算到参数自身声明单位；无量纲字面量按「参数自身单位」读（沿用 `tolerance.rs` 既有约定）。未知 `@param` 参数名（如 `mni =`）从静默忽略改为编译错误。 |
| 5 | `evaluator.rs` 传 `env` 进草图、拒绝过约束/不收敛 | `solve_sketches(&module.sketches, &env)` 用真实参数环境（含设计表 override）求值草图；`PlanarSketchSolver::try_solve(30, 1e-9)` 的状态被**逐类区分**：`OverConstrained` → "is over-constrained … constraints [i, j] … 不是慢收敛"；`NotConverged` → "did not converge in N iterations … 不是冲突"；`InvalidInput` → 结构化原因。三者不再合并成一个 "失败"。 |
| 6 | 重写轮廓抽取，支持圆/弧/内外孔，**彻底删除 100×80 谎言** | 新模块 `sketch.rs`：`extract_profile` 把 `circle` 作为解析闭环、把 `arc` 与 `line` 按端点重合（`1e-6 mm`）链接成闭环、同圆心同半径且扫掠合计 360° 的弧组**提升为精确圆**、其余含弧闭环按 `ARC_CHORD_SAGITTA_MM = 1e-3 mm` 离散；随后用面积最大者定为外轮廓、其余按「内含 / 相交 / 无关」分类成孔 / 跨边界孔 / 未参与轮廓，嵌套孔→显式拒绝，自交轮廓（领结）→ 2D 诊断显式拒绝。`evaluator::resolve_section` 删除三处隐式矩形：`extrude` 无 section → `Err`（要求 `sketch=` 或同时给 `width`+`depth`）、`revolve` 缺 `inner_radius/outer_radius/height` → `Err`、`sweep` 缺 `width/height` → `Err`。`extrude_section` 用 `create_cylinder` 造精确圆轮廓、用 `BatchKernel::subtract_many` 批量挖孔。 |
| 7 | 提供 `aether_lang::sketch::solve_sketch_json`（< 10 ms） | 纯 Rust、零新增依赖（手写 JSON reader/writer，~250 行）；请求把草图实体交给**与 DSL 完全同一条** `solve_sketch_items` 路径，响应含 `ok/status/dof/max_residual/iterations/conflicting_constraints/redundant_constraints/error/points/profile`。详见 §4 的签名与语义（供 WP-19.1 挂 `POST /api/sketch/solve`）。 |

额外（被新测试暴露、同属本 WP 语义的）修复：
- 未知草图语句（`sketch s { lnie l0(a,b); }`）从「当实体吞掉」改为编译错误（**已由 `unknown_sketch_statement_is_refused_with_a_suggestion` 钉住**：错误名 + 24 个关键字的建议列表 + 不产出实体）；`sketch s { line, arc }` 这种**只有实体种类、无几何**的声明式块仍被接受（记录在 `entities`），但其挤出会得到明确 "declares no geometry / no closed contour" 拒绝。
- 约束类型表与 `aether-math` 对齐：`angle / equal_length / equal_radius / concentric / midpoint / point_on_circle / point_on_line / fix_x / fix_y / tangent_arc_line / tangent_arc_arc` 现在真正接进 DSL（基线里这些名字只在求解器存在，DSL 匹配不到就静默丢弃）。

---

## 2. 完成判据自检

| # | 判据 | 命令 | 实测值 | 结论 |
|---|---|---|---|---|
| 1 | 格式门 | `cargo fmt --all -- --check` | exit 0，无 diff（`fmt_check.log` 为空） | 通过 |
| 2 | clippy 门 | `cargo clippy -j 2 -p aether-lang --all-targets -- -D warnings` | exit 0，0 warning / 0 error（`clippy.log`） | 通过 |
| 3 | `aether-lang` 全测试 | `RUST_TEST_THREADS=1 cargo test -j 1 -p aether-lang` | **92 passed / 0 failed / 0 ignored**（lib 24 + `wp202_acceptance` 16 + `wp202_proven_red` 6 + 既有 integration 46 + doctests 0；`lang_full.log`） | 通过 |
| 4 | 判据 `sketch_circle_with_hole_extrudes_exact_annulus` | `cargo test -p aether-lang --test wp202_acceptance sketch_circle_with_hole` | 通过；实测见下方「环状截面」行与 `annulus_measurement.log` | 通过 |
| 5 | 判据 `sketch_overconstrained_fails_loudly` | 同上整包 | 通过：`over-constrained` + `constraints [0, 1]`，且断言消息**不含** "did not converge"；`max_iterations:0` 走 `not_converged` 且提示 `raise max_iterations` | 通过 |
| 6 | 判据 `sketch_solve_json_under_10ms` | 同上整包（3 次独立运行，每次 6 个样本） | 冷 0.345–0.608 ms、热 0.149–0.185 ms、约束样本 0.078–0.108 ms，**全部 < 10 ms**（`solve_sketch_json_timing.log`） | 通过 |
| 7 | 下游零回归（`aether-app` golden） | `RUST_TEST_THREADS=1 cargo test -j 1 -p aether-app --test golden_cad_benchmarks` | **11 passed / 0 failed**（`downstream_golden.log`） | 通过 |
| 8 | 下游编译与语义面（自证附加项） | `cargo check -p aether-app -p aether-mcp -p aether-assembly`；`cargo test -p aether-app --test {capability_boundary_eval, wp_s7_degenerate_rejection, wp_k9_tolerance_product, wp_w10_cli_contract}`；`--test {wp_d4_drawing_export, wp_slie_lie_fixes, wp_w10_cli_contract}` | 全部 exit 0：capability 1 / s7 **3** / k9 2 / w10 6 / d4 4 / slie 8（`downstream_check.log`、`downstream_capability_w10.log`、`downstream_wp_s7.log`、`downstream_app_tests.log`） | 通过 |
| 9 | 新增测试数 ≥ 该 WP 覆盖 K 数（6 条动作） | 同上 | 新增 **22** 条（`wp202_proven_red` 6 + `wp202_acceptance` 16） | 通过 |
| 10 | 审查收口 1：`fixed` 第 7 条（未知草图语句报错）必须有回归用例（否则 `fixed` 不成立） | `cargo test -p aether-lang --test wp202_acceptance unknown_sketch_statement_is_refused_with_a_suggestion` | 通过：`Err` 消息 `unknown sketch statement 'lnie'` + `suggestion` 含 `Supported:` 与全部 24 个关键字（实体 4 + 约束 20）；`evaluate` 在 parse 期即失败（无 AST → 无实体）；同一草图去掉错字后正常建出 `0.5*10*10*5 = 250 mm³`（rel 1e-12）；`sketch s { line, arc }` 声明式仍可解析 | 通过 |
| 11 | 审查收口 2：`drafted 多边形锥台` 必须证明**建出来的形状是对的**（不只 `volume>0`+水密） | 同上整包 | 通过：方形棱台闭式解 `V = h/3 (A_bot + A_top + sqrt(A_bot·A_top))`，`a=20, h=10, θ=2°`、每面内缩 `d = h·tanθ` → `top_side = 19.301584610`；实测 **3861.942868888871** vs 解析 **3861.942868888870**，**rel 1.178e-16**（≤ 1e-9）；同时断言与「棱柱 4000」相差 > 1（draft 不被丢弃） | 通过 |
| 12 | 审查收口：`圆轮廓 + draft≠0` 的**拒绝**必须被用例钉住（未钉死的拒绝会被下次重构悄悄改成"成功"） | `cargo test -p aether-lang --test wp202_acceptance drafted_circular_contour_is_refused_not_faked` | 通过：`Err`，消息点名 `draft` + `cone` + `sketch 'ring'`；`evaluate` 只返回 `Err`（无 report → 无 snapshot → 无体积）；无 draft 的同截面仍为精确环域（rel 1.7e-15）；drafted **多边形**截面仍正常建出锥台实体；drafted **圆孔**同样被拒且文案点名 `hole`（`drafted_circular_refusal.log`） | 通过 |

**环状截面（独立解析式对照）**

```
annulus: sketch=50265.482457436607  exact_analytic=50265.482457436694  rel=1.737e-15
         kernel_sub=50265.482457436607 (rel=1.737e-15)   ← 独立路径①：内核 cylinder − cylinder
         revolve=50265.482457436687     (rel=1.448e-16)  ← 独立路径②：内核 revolve 环矩形
         sketch-vs-sub rel=0.000e0   sketch-vs-revolve rel=1.592e-15
```

- 解析式：`V = π (R_o² − R_i²) h = π (50² − 30²) · 10 = 50265.482457436694 mm³`（外圆柱减内圆柱）。
- 容差依据：判据用 `rel ≤ 1e-9`，实测 `1.737e-15`，留 **6 个数量级**余量。之所以能做到：圆轮廓走 `create_cylinder`（解析体积 `πr²h`），挖孔走 `BatchKernel::subtract_many` 的 exact B-Rep 折叠路径，全程没有弦离散。任何“折线近似圆”的实现该用例都会在 `~1e-4`（444 弦）到 `~4e-3`（40 弦）量级失败——`arc_chording_is_reported_not_hidden` 正是用这个量级反证“弦化必须被上报”。
- 该用例同时把 **内孔存在性**钉死：`bbox_max[0] = +50`、`bbox_min[0] = −50`，即外径不被内孔吃掉；若实现退化成外接矩形/实心圆柱，体积或 bbox 立刻不符。

---

## 3. proven-red

基线提交：`e00604f`（工作树 `task/wp-20-2` 起点；交付提交 `20e84ca`）。做法：把 `crates/aether-lang/src/{ast.rs,parser.rs,evaluator.rs,lib.rs}` 用 `git checkout` 恢复到 HEAD、临时移走新文件 `src/sketch.rs`，只保留 `tests/wp202_proven_red.rs`（**该文件的 6 条用例刻意只用基线已有的 API 表达**：`parse_aether_module` + `IncrementalDagEvaluator::evaluate` + `SketchItemAst::Constraint{scalar}`，因此它能在基线**编译通过并跑红**，不是编译错误冒充红）。

命令：`RUST_TEST_THREADS=1 cargo test -j 1 -p aether-lang --test wp202_proven_red` → **exit 101，0 passed / 6 failed**（`proven_red_run1.log`；结构化记录 `proven_red.json`）。

| 用例 | 修复前实测 | 根因（真实代码位置） |
|---|---|---|
| `sketch_coordinate_units_are_not_dropped` | 体积 **25.400000000000** vs 期望 16387.064（rel 9.984e-1） | `parser.rs::parse_signed_number` 只取 `Number.value`，`unit` 丢弃 |
| `negative_constraint_scalar_keeps_its_sign` | `scalar == 30.0`（应为 −30.0） | `parse_sketch_block` 约束参数循环的 `_ => { self.advance(); }` 吞掉 `Minus` |
| `at_param_bound_expression_is_not_ignored` | `min_declared == false`，`min` 停在 2.0 | `parse_module` 仅 `if let Expr::Number{..}` 接受 `min/max/step` |
| `extrude_without_a_section_does_not_invent_a_100x80_rectangle` | **80000.0 mm³**（100×80×10 凭空矩形） | `evaluator.rs::execute_call_on_kernel` 的 `"extrude"` 分支：map 未命中 → `get_scalar(args,"width",100.0)`/`("depth",80.0)` 隐式矩形（revolve 10/30/40、sweep 12/8 同型） |
| `circle_and_hole_section_reaches_the_kernel` | `Err("Undefined parameter or solid reference 'ring'")` | `extract_closed_sketch_loop` 只认折线邻接（`line_pairs.len() >= 3`），圆/弧不进轮廓 |
| `over_constrained_sketch_is_refused` | 成功返回 **1750.0 mm³** | `solve_module_sketches` 的 `let _res = solver.solve(30, 1e-9);` 丢弃 `SketchSolveStatus` |

修复后同一命令 **6 passed / 0 failed**（`proven_red_after.log`），6 条用例保留为回归测试。

**`100×80` 回退的真实定位结论：存在。** 但触发路径与文档描述不同，须如实记录：`sketch = <标识符>` 时会先经 `eval_call_args` 的标识符解析，未命中通常更早抛 `Undefined parameter or solid reference`，所以 100×80 真正可触发的是「**缺 `sketch` 实参**」或「`sketch` 以字符串给出且未命中」——实测前者即 80000.0 mm³。

**新增能力的基线证据（不计入上面的 6 条行为红）**：`wp202_acceptance` 在基线上**编译失败**——`error[E0432]: unresolved import aether_lang::sketch`、`E0599: no method named span`、`E0609: no field span on FeaturePipeline`（`acceptance_baseline_compile.log`）。这是“能力不存在”的编译期证据，不与行为红混算。

---

## 4. 影响面

### 4.1 改动文件（写域内 + 1 处机械必需：`lib.rs` 模块注册，**已获 Lead 豁免**）

| 文件 | 性质 |
|---|---|
| `crates/aether-lang/src/sketch.rs` | **新增** 2094 行：草图求值、约束映射、轮廓抽取（圆/弧/内外孔/自交）、`SketchSections`、手写 JSON reader/writer 与 `solve_sketch_json` |
| `crates/aether-lang/src/ast.rs` | `+69 / −0`：`SketchItemAst` 全变体加 `span`、新增 `Arc` 变体、`Point.x/y` 与 `Circle.radius` 由 `f64` 改为 `Expr`、`Constraint` 加 `scalar_unit`/`scalar_expr`、`FeaturePipeline.span`、`SketchDecl/SurfaceDecl/PmiAnnotationDecl` span 语义升级 |
| `crates/aether-lang/src/parser.rs` | `+428 / −?`：草图块重写（表达式坐标、有符号+带单位约束值、`arc` 实体、未知语句报错、声明式实体种类）、`@param` 表达式求值与未知参数名报错、`let`/`sketch`/`surface`/`@` 全跨度；新增 `pub fn sketch_constraint_entity_arity` / `normalise_sketch_scalar` |
| `crates/aether-lang/src/evaluator.rs` | `+463 / −?`：删除 `solve_module_sketches` 与 `extract_closed_sketch_loop`；新增 `SectionSource/resolve_section/extrude_section/sketch_plane_axes`；`extrude/revolve/sweep` 改走 section 解析并**删除隐式矩形**；`eval_call_args` 的 `sketch` 参数改为恒为名字 |
| `crates/aether-lang/src/lib.rs` | `+1`：`pub mod sketch;` —— 新建模块若不在模块树注册则不可达，属机械必需；**Write-scope 白名单原本未列此文件，Lead 已追认豁免并记入台账** |
| `crates/aether-lang/tests/wp202_proven_red.rs` | **新增** 219 行 / 6 条 |
| `crates/aether-lang/tests/wp202_acceptance.rs` | **新增** 约 900 行 / 16 条（含两轮审查收口新增的 `drafted_circular_contour_is_refused_not_faked` 与 `unknown_sketch_statement_is_refused_with_a_suggestion`） |

### 4.1b 计时口径声明（避免误读）

`sketch_solve_json_under_10ms` 与 `solve_sketch_json_timing.log` 的样本全部来自 **debug 构建**
（`profile = dev/test`，`opt-level` 由工作区 `[profile.test]` 决定，未做 release 优化）。
判据 `< 10 ms` 用 **debug 数字达标**是更强的证据：`release`/`opt-level=3` 只会更快，因此不存在
"release 才行"的隐患。后续若有人引用这组数字，请按「debug 构建实测，release 只会更快」表述。

### 4.2 公开 API 是否变更：**有**

**新增（`aether_lang::sketch`）**

```rust
pub const DEFAULT_MAX_ITERATIONS: usize = 30;
pub const DEFAULT_TOLERANCE: f64 = 1e-9;
pub const ARC_CHORD_SAGITTA_MM: f64 = 1e-3;
pub const DRAWING_CHORD_SAGITTA_MM: f64 = 0.05;
pub const CHAIN_TOLERANCE_MM: f64 = 1e-6;

pub enum SketchLoop { Polygon(Vec<[f64;2]>), Circle { center: [f64;2], radius: f64 } }
pub struct SketchProfile { name, outer: SketchLoop, holes: Vec<SketchLoop>,
                           arc_chord_count: usize, arc_sagitta_mm: f64,
                           open_chain_count: usize, crossing_holes: usize, unused_contours: usize }
pub struct SolvedSketch { name, status: SketchSolveStatus, dof, max_residual, iterations,
                          conflicting_constraints, redundant_constraints,
                          points: Vec<SolvedPoint>, profile: Option<SketchProfile>, profile_error: Option<String> }
pub struct SketchSections { /* profiles + problems */ }
pub struct SolvedPoint { name: String, id: usize, x: f64, y: f64, fixed: bool }

pub fn solve_sketch_json(request_json: &str) -> String;                       // ← WP-19.1 的挂载点
pub fn solve_sketches(decls: &[SketchDecl], env: &HashMap<String, f64>) -> SketchSections;
pub fn solve_sketch_decl(decl: &SketchDecl, env: &HashMap<String,f64>, max_iterations: usize, tolerance: f64) -> Result<SolvedSketch, String>;
pub fn solve_sketch_items(name: &str, items: &[SketchItemAst], env: &HashMap<String,f64>, max_iterations: usize, tolerance: f64) -> Result<SolvedSketch, String>;
```

**`solve_sketch_json` 契约（给 WP-19.1 的 `POST /api/sketch/solve`）**

- 请求：`{ "name"?, "points":[{name?, x, y, fixed?}], "lines":[{name?, p1, p2}], "circles":[{name?, center, radius, fixed_radius?}], "arcs":[{name?, center, radius, start_angle_deg, end_angle_deg, fixed_radius?}], "constraints":[{type, args:[...], value?}], "max_iterations"?, "tolerance"? }`；引用可写名字或点下标。
- 响应：`{ok, status, dof, max_residual, iterations, conflicting_constraints, redundant_constraints, error, points[], profile|null}`；`status ∈ {converged, under_constrained, over_constrained, not_converged, invalid_input, invalid_request}`。
- **`ok == true` 仅当 `converged` / `under_constrained`**；即使 `ok == true`，若 `profile == null` 会在 `error` 里给出“没有闭环轮廓”的原因（求解成功但无截面是一个真实答案，不是失败）。
- 纯 Rust、零新增 crate 依赖、单次调用 < 1 ms（见 §2）；无 I/O、无全局状态，可并发调用。

**行为/语义变更（调用方需要知道）**

1. `extrude` / `revolve` / `sweep` **不再**在缺 section 时造默认矩形：必须给 `sketch = <name>`，或同时给出全部显式尺寸（`width`+`depth` / `inner_radius`+`outer_radius`+`height` / `width`+`height`）。既有“显式矩形”写法 100% 保留（`tools/gate_s/cases/*.json`、`docs/evidence/deep_test/models/*.aether`、`rewriter.rs` 夹具都用的显式形式）。
2. `SketchItemAst::Point.x/y`、`Circle.radius` 类型由 `f64` 改为 `Expr`：读这些字段的下游要改成 `eval_expr_scalar` 或读新的 `sketch.rs` API。**实测无下游读取**（`aether-app`/`aether-mcp` 只读 `Constraint{kind, scalar, ..}`）。
3. `SketchItemAst::Constraint` 新增 `scalar_unit` / `scalar_expr` 字段——下游用 `..` 解构，**编译零改动**（已 `cargo check -p aether-app -p aether-mcp -p aether-assembly` 验证）。
4. 新增编译期错误面（更严格）：未知草图语句、未知约束类型、未知 `@param` 参数名、负长度约束、角度单位写进长度槽位、`extrude` 以外的未知 section 源。
5. 语义面：`sketch` 块即使未被任何 feature 使用，也会被求解；但**求解失败只在使用点报错**（`SketchSections` 把“可用 section”和“不可用原因”分开），因此装饰性草图不会拖垮整个模型——`rewriter.rs` 的 `sketch flange_profile { line, arc }` 夹具与 `cam_profile`（含一条对称轴线 + 一个与外轮廓不相交的圆）都因此保持可用，且“未参与轮廓的几何”会进 `healing_warning`。

### 4.3 是否触碰契约 / 既有断言

- 未改 `aether-contracts`；未新增 RPC/REST 契约（`solve_sketch_json` 是 crate API，HTTP 挂载属 WP-19.1）。
- **既有测试一条未删、未 `#[ignore]`、未放宽容差**；`rewriter.rs` 的 3 条内嵌测试全部保持通过（它们是 WP-20.3 的写域，本 WP 只让代码兼容它们，未改一行）。
- 过程中发现并修掉的一个**下游消息回归**：`aether-app/tests/wp_s7_degenerate_rejection.rs` 要求领结截面的拒绝文案包含 `self-intersect`。新的 2D 轮廓抽取最初先报 “zero area” 导致该断言失败；最终在 `extract_profile` 增加 `SketchLoop::self_intersections()`，在面积判断之前先报 “is self-intersecting (N crossing(s) between non-adjacent edges)”——文案更准且 `wp_s7` 3/3 通过。

---

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **【`not_covered` · 已裁决 · 路由 WP-22.1】带拔模的圆轮廓挤出**（`extrude(sketch = <circle>, draft ≠ 0)`）：圆 + 拔模是**圆锥壳**，`GeometryKernelTrait` 没有「按草图轮廓 + draft 生成真锥壳」的通道（`create_cylinder` 不带锥度，`cone_solid` 只覆盖同轴圆锥）。Lead 裁决：**维持显式拒绝**，不用近似面去"填"，以免弄脏 WP-18.1/WP-20.2 建立的真几何口径；真锥壳（`BRepOffsetAPI_MakeDraft`）属 **WP-22.1** 的写域与判据。
   - 拒绝已被用例钉死：`drafted_circular_contour_is_refused_not_faked`（`crates/aether-lang/tests/wp202_acceptance.rs`）。
   - 实测拒绝原文：`extrude: the outer contour of sketch 'ring' is a circle and the extrusion requests draft = 2 deg; a drafted circular contour is a cone shell and is not part of this work package. Remove the draft or draw the contour with lines`
   - 用例同时断言：① 消息点名 `draft` / `cone` / 草图名（不是泛泛的 "invalid argument"）；② **不产出任何实体**（`evaluate` 返回 `Err`，因此没有 snapshot、没有体积，尤其没有 `πr²h` 之类的近似值）；③ 相邻合法情形仍成立——无 draft 的同截面是精确环域（rel 1.7e-15），**多边形**截面 + draft 仍正常建出锥台实体，**圆孔** + draft 同样被拒且文案点名 `hole`。
   - 证据：`docs/evidence/waves/WP-20.2/drafted_circular_refusal.log`。
2. **`revolve` / `sweep` 的圆轮廓与带孔轮廓**同样显式拒绝（旋转体需要 `(r, z)` 轮廓；扫掠需要单一闭环）。均为能力边界，文案已写明替代写法（`cylinder` / `revolve` 显式矩形）。
3. **跨 `aether-math` 的构造几何（`construction`）在 DSL 侧尚无对应关键字**：`sketch_solver` 支持 `construction` 线段/圆/弧，DSL 目前用「未参与闭环的几何」自动当参考几何处理（并上报）。若 WP-20.4 的 2D 画布需要显式构造线，需要新增 `construction line …` 语法——本 WP 未擅自扩展语法。
4. **`tools/gate_s` 未由本代理执行**（按规矩由 Lead 跑门禁）。已用脚本核对**全部调用点**：`docs/evidence/**/*.aether` + `tools/gate_s/cases/*.json` 共 **130 文件 / 392 处** `extrude|revolve|sweep` 调用，**0 处**依赖被删除的隐式矩形默认值（`check_no_implicit_section.py` → `RESULT: PASS`，`check_no_implicit_section.log`），因此删默认值不应产生几何回归；最终仍以 Lead 的 Gate-S 结果为准。
5. **`solver_statuses_stay_distinguishable` 只是互异校验**：它仅做 `assert_ne!`（`OverConstrained ≠ NotConverged ≠ Converged`），**三态判据的实际责任由另外两条用例承担**——`sketch_overconstrained_fails_loudly`（冲突 + 消息互不含对方语义）与 `solve_sketch_json_reports_statuses_and_errors`（`not_converged` / `over_constrained` / `invalid_request` 的 API 级状态字符串）。因此本条不作为任何状态的唯一证据。
6. **`proven_red` 的基线是分支尖 `e00604f`**，不是派单书写的 `master @ 4198d10`（后者是本分支祖先）。如果 Lead 要求以 `4198d10` 为基线复跑，需要重新 checkout 后在同树跑同一条命令——预计同样 6 红（这 4 类缺陷在这两个提交之间没有相关改动）。

---

## 6. 证据索引（`docs/evidence/waves/WP-20.2/`）

| 文件 | 内容 |
|---|---|
| `proven_red.json` | 结构化 proven-red（基线 commit / 命令 / 6 条用例的实测与根因 / 新增能力的编译期证据） |
| `proven_red_run1.log` | 基线跑红：`0 passed; 6 failed`（含每条 panic 文本与实测数值） |
| `proven_red_after.log` | 修复后：`6 passed; 0 failed` |
| `acceptance_baseline_compile.log` | `wp202_acceptance` 在基线的编译失败（能力不存在的证据） |
| `acceptance_after.log` | 验收套件：**`16 passed; 0 failed`** |
| `annulus_measurement.log` | 环域体积 vs 两条独立解析/内核路径的 15 位数值与相对误差 |
| `solve_sketch_json_timing.log` | 3 次独立运行的冷/热/约束样本耗时（全部 < 10 ms） |
| `fmt_check.log` / `clippy.log` | 空 / `Finished`：两道机器门 exit 0 |
| `lang_full.log` | `aether-lang` 全量：**92 passed / 0 failed** |
| `downstream_golden.log` | `aether-app --test golden_cad_benchmarks`：11 passed / 0 failed |
| `downstream_check.log` | `cargo check -p aether-app -p aether-mcp -p aether-assembly`：exit 0 |
| `downstream_capability_w10.log` / `downstream_app_tests.log` / `downstream_wp_s7.log` | 下游语义面测试（capability 1 / k9 2 / w10 6 / d4 4 / slie 8 / s7 3 全绿） |
| `check_no_implicit_section.py` / `.log` | 392 处 `extrude/revolve/sweep` 调用点扫描：0 处依赖被删除的隐式默认矩形（`RESULT: PASS`） |
| `drafted_circular_refusal.log` | 审查收口：圆轮廓 + draft≠0 的 `Err` 原文（`drafted_circular_contour_is_refused_not_faked`） |
| `acceptance_measurements.log` | 验收套件 `--nocapture` 全量输出：环域 / 锥台 / 计时 / 拒绝原文四组实测数值 |
