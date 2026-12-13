# WP-20.3 报告 · 双向 AST 重写器 v2 & `.aether` DSL v2

- 交付提交：`task/wp-20-3`（基线 `master @ 8cbc5bb`，`8cbc5bb7381073ef5604f28850d78940e9cd532a`）
- 工作树 / 分支：`.worktrees/wp-20-3` / `task/wp-20-3`
- 写域：`crates/aether-lang/src/{lexer.rs, ast.rs, parser.rs, evaluator.rs, rewriter.rs}`、`crates/aether-lang/tests/**`、`docs/evidence/waves/WP-20.3/**`。**未改** `sketch.rs` / `tolerance.rs` / `lib.rs` / `aether-math` / `Cargo.*` / 前端 / `tools/gate_s/**`（`lib.rs` 无需动：新代码全部落在既有模块里）
- 三数：**fixed = 4 / resolved = 12 / not_covered = 5**（口径见 §5；`fixed` 第 4 条是本 WP 自己引入、由独立审查 F1 抓出并当场修掉的值域取整缺陷）

---

## 1. 做了什么（逐条对应计划 §4 的 WP-20.3 动作）

计划把本 WP 的动作写成三段：①`rewriter.rs` 的无损结构编辑 5 个函数 ②DSL v2 的 6 项语法/语义 ③验证增量 DAG 缓存 `cache_hits > 0`。

### 1.1 ① 重写器（全部是"字节拼接"，不是"重打印 AST"）

统一的实现口径：**每次操作只替换一段源码区间，其余字节原样复制**，并且每个函数在返回前用 `parse_aether_module` 重新解析自己的输出，**解析不过就不返回**（`rewriter.rs::finish`）。"无损"因此是可判的：区间之外的注释、空行、缩进、tab、行尾空格、行尾符逐字节不变。

| # | 计划动作 | 落地 | 关键规则 |
|---|---|---|---|
| 1 | `delete_feature_step`（含依赖审计） | `rewriter.rs::delete_feature_step` | **删除前先审计**：①删链首步（多步管道）→ 报错并列出后续每一步（"step 1 'drill_hole', step 2 …, step 3 …"）②删单步管道 = 删整条 `let` → 报错并列出所有仍引用该实体的语句（`collect_referrers`：其它管道的 `base = …` / `target = …` / `part(solid = …)`）。无下游引用才真正删；删整条语句时只吞掉"独占的行"（行内还有注释就不吞） |
| 2 | `suppress` / `unsuppress` | `rewriter.rs::{suppress,unsuppress}_feature_step` + `parser::parse_pipeline_call` 的 `~` + `evaluator` 跳过 | 语法 `|> ~fillet(…)`；`~` 只插在算子名前，所以 `suppress` 只加 1 字节、`unsuppress` 后**逐字节回到原文**（实测 `restored == SRC`）。链首步禁止抑制（parser 与 rewriter 都拒，文案同一条规则）；求值期跳过 = 无 snapshot、无 kernel 调用、无缓存槽位 |
| 3 | `reorder` | `rewriter.rs::reorder_feature_steps` | 入参是"槽位 → 原步号"的置换；**步文本整体搬、分隔符（`|>` + 缩进 + 换行）原地不动**，所以重排不会重排格式；`order[0]` 必须是 `0`（链首是源实体）；重排后重新解析，每步 `span` 重新精确指向自己的文本（实测 4/4） |
| 4 | `upsert_feature_args` | `rewriter.rs::upsert_feature_args` | 值以**原始 DSL 文本**传入（调用方决定表达式）；已存在的具名参数只换它的 value span，新的追加在最后一个参数之后（无参数列表时现造一个）；按 offset 降序应用并做重叠检查；结果重新解析 |
| 5 | `upsert_sketch_block`（供 WP-19.1 的 `POST /api/edit` 与 CLI `edit`） | `rewriter.rs::upsert_sketch_block` | 传入整块 `sketch name { … }` 文本；替换时只换该块 span（独占行时连行一起换），**不触碰文件其它行**；新增时只在文件末尾**追加**字节；替换后重新解析并核对"该草图条目数与所给文本一致"，防止把块写进错位置。**本 WP 只提供函数，未改 `aether-app`** |

### 1.2 ② DSL v2（"能真求值"，不是只解析）

| # | 语法 | 语义 |
|---|---|---|
| 6 | 标量 `let` | `let half = side * 0.5 + 2.0mm;`。绑定**不在解析期折叠**，而是存进 `ModuleAst.scalars`，由求值器在 `@param`（含设计表 override）之后按声明序求值注入 env。实测：`body=60mm` override 时 `base` 体积 2200 → 3200 |
| 7 | 三角/数学函数 | `sqrt abs min max pow floor ceil round sin cos tan asin acos atan atan2 exp ln log10 pi`，新 `Expr::Call`（求值期求值，不折叠）。角度约定：求值器基准单位是**弧度**，`deg` 字面量作 `sin/cos/tan` 实参时换算成弧度（`sin(30.0deg)=0.5`，与 `@param(d=30.0deg)` 一致），反三角返回弧度。未知函数名 → 报错并列出全部支持函数 |
| 8 | `if / else` | 语句级；条件必须**由字面量折叠**（新增 `< > <= >= == !=` 词法记号，纯增量：这些字符此前是词法错误）。条件读 `@param` 时**显式拒绝**并说明"参数可被 override，不能在解析期定分支"，绝不悄悄用默认值折。支持 `else if` 链，恰好一个分支进 sink |
| 9 | `for` | `for i in 3 { … }`。按迭代次数把同一段 token 范围重读 N 遍：循环变量代成当次字面量，体内每个具名绑定加 `_<i>` 后缀，体内对它的引用同步改名 → 实测 `boss_0/boss_1/boss_2`，体积 1000/2000/3000 |
| 10 | `fn` 自定义特征宏 | `fn pad(len=…, wid=…, d=…) = extrude(…) \|> fillet(…);`，调用处**解析期展开**成真实步骤（位置/具名/默认值三种传参都支持），展开出的步带 `macro_origin` 且 span 重定位到调用点 |
| 11 | `import` 模块 | `import "lib.aether";`；按**引用文件目录**解析（`parse_aether_module_in_file`），无路径时按工作目录；循环 import 报错。只合并被导入模块的 **`fn` 宏与标量绑定**（带重名检测），草图/特征管道**拒绝合并**——它们的 span 指向别的文件，合并会让无损重写器把文本拼进错文件 |

### 1.3 ③ 缓存

| # | 动作 | 实测 |
|---|---|---|
| 12 | 验证 `cache_hits > 0` | 同一脚本同一 evaluator 连求两次：第一次 `cache_hits=0 / kernel_calls=4`，第二次 **`cache_hits=4 / kernel_calls=0`**（`measurements.log`）。判据用 `assert!(second.cache_hits > 0)` + `assert_eq!(second.cache_hits, 4)` 双向钉死，同时断言第二次不碰 kernel |

---

## 2. 完成判据自检

| # | 判据 | 命令 | 实测 | 结论 |
|---|---|---|---|---|
| 1 | `ast_rewriter_delete_suppress_reorder_roundtrip` | `cargo test -j 1 -p aether-lang --test wp203_acceptance`（15 条） | **pass**。删除：`594 → 512`（delta 82），区间前逐字节相同、`\n    \|> fillet` 起的尾部逐字节相同、`// bore` 尾注存活；抑制：`+1` 字节且 `unsuppress` 后 `restored == source`；重排：顺序 `[extrude,drill_hole,drill_hole,fillet]`、4/4 span 精确、体积 204897.778649697051 vs 原 204897.778649696993、区间外逐字节相同；定点：delete→parse→suppress→parse→unsuppress 回到同一串，`upsert` 写同值 0 字节变化 | 通过 |
| 2 | `dsl_v2_fn_for_if_import_and_cache_hits` | 同上 | **pass**。`features = [base, pin_0, pin_1, pin_2]`、`scalars = [half, root, flag]`、`macros = [pad]`、`imports = 1`；体积 2200.0 / 16 / 32 / 48；**`cache_hits` 0→4、`kernel_calls` 4→0**；`body=60mm` override 后 base 2200→3200 | 通过 |
| 3 | 格式门 | `cargo fmt --all -- --check` | exit 0（`fmt_check.log` 为空） | 通过 |
| 4 | clippy 门 | `cargo clippy -j 2 -p aether-lang --all-targets -- -D warnings` | exit 0（`clippy.log`） | 通过 |
| 5 | `aether-lang` 全量 | `RUST_TEST_THREADS=1 cargo test -j 1 -p aether-lang` | **118 passed / 0 failed / 0 ignored**（lib 24 + wp202_acceptance 16 + wp202_proven_red 6 + **wp203_proven_red 10** + **wp203_acceptance 15** + **wp203_measurements 1** + 既有 integration 46 + doctests 0；`lang_full.log`） | 通过 |
| 6 | 同一套 `--no-default-features`（W2 教训：analytic 构建不许变红） | `cargo test -j 1 -p aether-lang --no-default-features` | **118 passed / 0 failed**（`lang_no_default_features.log`）。本 WP 未引入任何 OCCT 依赖，`[features] default` 为空，两条构建是同一条代码路径。**口径声明**：该日志用 `--lib --test <18 个已提交 target>` 显式列出目标，因为审查代理当时在同一工作树里放了未跟踪的探针 `tests/zz_review_probe.rs`（其 `probe_cache` 与本次改动无关），显式列目标可让证据只反映本 WP 的代码 | 通过 |
| 7 | 下游零回归 | `cargo test -j 1 -p aether-app --test golden_cad_benchmarks` | **11 passed / 0 failed**，exit 0（`downstream_golden.log`）。其中 `gold_06_bidirectional_ast_and_incremental_dag` 与 `gold_07` 直接跑 `rewrite_step_argument` / `append_feature_pipe` | 通过 |
| 8 | 新增测试数 ≥ 覆盖 K 数 | — | 新增 **26** 条（proven-red 10 + acceptance 15 + measurements 1），K = 12（5 重写动作 + 6 DSL 项 + 1 缓存） | 通过 |

**"无损"判据的实测方式**（不是"看起来没变"；下面是**唯一一份**夹具 `tests/support/wp203_fixtures.rs`、**594 字节**，`wp203_acceptance` 与 `wp203_measurements` 共用它，所以数字只有一套）：

```
fixture: 594 bytes, 1 pipeline(s), 4 step(s)
delete: len 594 -> 512 (delta 82); prefix identical = true; tail identical = true; '// bore' kept = true
suppress: +1 byte, restored byte-identical = true
suppress: snapshots 3 (was 4), volume 205946.903508512652 (was 204897.778649696993)
reorder: order ["extrude","drill_hole","drill_hole","fillet"], spans exact [true,true,true,true],
         volume 204897.778649697051 (was 204897.778649696993)
F1 envelope: request 100.0 mm -> written `param len_in = 3.937007874in` -> evaluates to 100.000000000 mm
             (declared max 100.000000000)
```

> **旧快照作废声明（审查 F2）**：本报告早先引用的 `delete: 431 -> 356 (delta 75)` 来自一个**临时探针的旧夹具**（不含块注释、与验收夹具不是同一份），已作废。现在 §2 与 `measurements.log` 都指向同一份 594 字节夹具、同一次运行（`wp203_measurements`，已提交，可复跑）。

**依赖审计实测原文**（`measurements.log`）：

```
audit(base): cannot delete step 0 of pipeline 'plate': it is the base solid of the chain and 3 downstream
step(s) consume it — step 1 'drill_hole', step 2 'drill_hole', step 3 'fillet'. Delete the pipeline
instead, or reorder the chain so another step starts it
audit(pipeline): cannot delete pipeline 'Housing': deleting its only step would remove the solid that
1 statement(s) still reference — let Pocket step 0 (boolean_subtract): argument 'base'
```

**DSL v2 各项实测**（`measurements.log`，同一次运行）：

```
dsl: features ["base","pin_0","pin_1","pin_2"], scalars ["half","root","flag"], macros ["pad"], imports 1
dsl: volumes [("extrude",2200.0), ("extrude",16.0), ("extrude",32.0), ("extrude",48.0)]
dsl: cache_hits first=0 kernel_calls=4 | second=4 kernel_calls=0
dsl: body=60mm override -> base volume 3200.0
dsl: math sqrt(400.0)=20 sin(30deg)=0.49999999999999994 atan2(1,1)=0.7853981633974483 pi()=3.141592653589793
```

**审查 F1 的复现与修复**（`rewritten_value_stays_inside_the_declared_envelope`）：入参
`rewrite_param_value(<2.0in, max=100mm>, "len_in", 100.0)`：

| | 写出的字面量 | 再求值 |
|---|---|---|
| 修复前 | `3.937008in` | **100.0000032 mm > max 100 mm** → 模块可解析但求值被参数包络拒绝 |
| 修复后 | `3.937007874in`（按"向区间内取整 + 逐候选回读"选精度） | **100.000000000 mm ≤ max**，求值通过 |

---

## 3. proven-red

基线：**`8cbc5bb`**（分支起点，工作树 `task/wp-20-3`）。

做法：先写 `crates/aether-lang/tests/wp203_proven_red.rs`，**只用基线已有的 API**（`parse_aether_module`、`IncrementalDagEvaluator::evaluate`、`BidirectionalAstRewriter::{rewrite_param_value, rewrite_step_argument}`）并在**未改动 src** 的树上跑，因此 10 条红全是**行为红**，不是编译错误冒充。

命令：`RUST_TEST_THREADS=1 cargo test -j 1 -p aether-lang --test wp203_proven_red`
→ 基线 **exit 101，0 passed / 10 failed**（`proven_red_run1.log`）；修后 **10 passed / 0 failed**（`proven_red_after.log`）。

| # | 用例 | 修复前实测 | 根因 |
|---|---|---|---|
| 1 | `inch_parameter_rewrite_keeps_the_physical_length` | 体积 **19999.96** vs 期望 5080（rel 2.937） | `rewrite_param_value` 把 mm 数值配 `in` 后缀写出（还拿 mm 值与 in 界的 min/max 比） |
| 2 | `inch_literal_argument_rewrite_keeps_the_physical_length` | 体积 **129032** vs 5080（rel **24.40**，即 25.4 倍） | `rewrite_step_argument` 的 `DirectLiteral` 分支同型 |
| 3 | `undeclared_bounds_do_not_silently_clamp_an_edit` | 体积 **17000** vs 50000（rel 0.66） | 两条路径都 `clamp` 到裸 `param` 的**合成** min/max（`ast.rs` 明写那是 UI 提示、不是硬界） |
| 4 | `scalar_let_binds_and_drives_a_feature` | parse error 4:17 `Expected ;, found '*'` | 无标量 `let` |
| 5 | `math_calls_are_evaluated` | parse error 2:21 `Expected ;, found '*'` | 无数学调用 |
| 6 | `if_else_selects_exactly_one_branch` | lexical error 3:10 `Unexpected character '>'` | 无 `if`，也没有比较运算符 |
| 7 | `for_emits_one_pipeline_per_iteration` | parse error 2:1 `Unexpected top-level token 'for'` | 无 `for` |
| 8 | `fn_macro_expands_into_real_feature_steps` | parse error 2:1 `Unexpected top-level token 'fn'` | 无 `fn` |
| 9 | `import_pulls_a_module_into_the_current_one` | parse error 2:1 `Unexpected top-level token 'import'` | 无 `import` |
| 10 | `suppressed_pipe_step_is_kept_but_skipped` | parse error 3:8 `Expected identifier, found '~'` | 无抑制语法 |

**审查补记（不属于基线 proven-red）**：`fixed` 第 4 条（值域取整 F1）是本 WP **自己引入**的缺陷，基线不存在，所以没有"基线红"；它的证据是 `rewritten_value_stays_inside_the_declared_envelope` 与 `a_value_that_cannot_evaluate_is_refused_not_written` 两条用例加上 `measurements.log` 的 `F1 envelope` 行。同理 F3 的"import 静默丢弃"由 `import_refuses_declarations_it_cannot_carry` 钉住。

**能力不存在的编译期证据**（与行为红分开记）：把 5 个 src 文件恢复成基线后 `cargo check -p aether-lang --test wp203_acceptance` → exit 101，**30 条错误**，全部是 `E0432 unresolved import parse_aether_module_in_file`、`E0599 no associated function delete_feature_step / suppress_feature_step / unsuppress_feature_step / reorder_feature_steps / upsert_feature_args / upsert_sketch_block`、`E0609 no field suppressed on type PipelineCall`（`acceptance_baseline_compile.log`）。探针跑完后 src 已按键值恢复，`cargo test -p aether-lang` 复跑 **112 passed / 0 failed**。

---

## 4. 影响面

### 4.1 改动文件

| 文件 | 性质 |
|---|---|
| `crates/aether-lang/src/ast.rs` | `+97/−0`：新增 `Expr::Call`；`PipelineCall.{suppressed, macro_origin}`、`FeaturePipeline.derived`（都 `#[serde(default)]`）；`ModuleAst.{scalars, macros, imports}`；新类型 `ScalarBinding` / `MacroParam` / `FeatureMacroDecl` / `ImportDecl` |
| `crates/aether-lang/src/lexer.rs` | `+36/−?`：新增 `Lt/Gt/Le/Ge/EqEq/Ne` 词法记号（纯增量，此前这些字符是"Unexpected character"） |
| `crates/aether-lang/src/parser.rs` | `+1324/−?`（含 `parse_module` 拆成 `parse_statement` + `DeclSink`）：DSL v2 五种语句、`~`、数学调用、`for` 改名、宏展开、import 解析 |
| `crates/aether-lang/src/evaluator.rs` | `+212/−0`：标量绑定注入 env（重名/非有限值拒绝）、`Expr::Call` 求值、`eval_math_function` / `is_math_function` / `math_argument_in_base_units`、抑制步跳过 |
| `crates/aether-lang/src/rewriter.rs` | `+626/−?`：5 个新函数、`finish` 自解析闸、注释优先的删除区间、单位换算与"只 clamp 已声明界"的修复；`rewrite_step_argument` 的 `{:.3}` mm 格式保持不变（`aether-mcp` 自愈环断言 `radius = 2.000mm`） |
| `crates/aether-lang/tests/wp203_proven_red.rs` | **新增** 10 条（基线可编译的行为红） |
| `crates/aether-lang/tests/wp203_acceptance.rs` | **新增** 15 条（含两条计划判据、审查 F1/F3 两条、收口 ①② 的两条） |
| `crates/aether-lang/tests/wp203_measurements.rs` | **新增** 1 条：`measurements.log` 的**生产者**（打印 + 断言，可复跑） |
| `crates/aether-lang/tests/support/wp203_fixtures.rs` | **新增**：唯一一份 594 字节夹具，验收与测量两处共用（F2 的"三处数字互不相同"由此根治） |

### 4.2 公开 API 变更（调用方需要知道）

**新增（`aether_lang::rewriter::BidirectionalAstRewriter`）**

```rust
pub fn delete_feature_step(&str, &ModuleAst, step_index: usize) -> Result<String, String>;
pub fn suppress_feature_step(&str, &ModuleAst, step_index: usize) -> Result<String, String>;
pub fn unsuppress_feature_step(&str, &ModuleAst, step_index: usize) -> Result<String, String>;
pub fn reorder_feature_steps(&str, &ModuleAst, var_name: &str, order: &[usize]) -> Result<String, String>;
pub fn upsert_feature_args(&str, &ModuleAst, step_index: usize, args: &[(&str, &str)]) -> Result<String, String>;
pub fn upsert_sketch_block(&str, &ModuleAst, name: &str, block: &str) -> Result<String, String>;

// 写值类的"带裁决"变体（`POST /api/edit` 应该用这些）：
pub struct RewriteOutcome { pub source: String, pub validated: bool, pub validation_note: Option<String> }
pub fn rewrite_param_value_checked(…) -> Result<RewriteOutcome, String>;
pub fn rewrite_step_argument_checked(…) -> Result<RewriteOutcome, String>;
pub fn upsert_feature_args_checked(…) -> Result<RewriteOutcome, String>;
pub fn upsert_sketch_block_checked(…) -> Result<RewriteOutcome, String>;
```

**新增（`aether_lang::parser` / `aether_lang::evaluator`）**

```rust
pub fn parse_aether_module_in_file(src: &str, path: &std::path::Path) -> Result<ModuleAst, CompilerDiagnostic>;
pub fn eval_math_function(name: &str, args: &[f64]) -> Result<f64, String>;
pub fn is_math_function(name: &str) -> bool;
pub fn math_argument_in_base_units(name: &str, index: usize, arg: &Expr, value: f64) -> f64;
```

**行为变更**

1. `rewrite_param_value` / `rewrite_step_argument`：入参口径固定为"长度用 mm、角度用 deg"，落盘前换算成字面量自己的单位；**只对 `@param` 显式声明的界做 clamp**。mm 参数的行为逐字节不变（既有 3 条 rewriter 单测与 `aether-app`/`aether-mcp` 的 mm 用例全绿）。
2. **写值类重写在返回前会实跑一次求值**（`finish_evaluable`）：`rewrite_param_value` / `rewrite_step_argument` / `upsert_feature_args` / `upsert_sketch_block` 只要产出"能解析但不能求值"的模块就返回 `Err`（例如写出的值落在参数包络之外、或草图被写成不可用状态）。判定口径：先把**原**模块也求值一次，原模块本来就求不了值（装配模块、内核造不出的特征、未解析引用）时不归咎于本次编辑。
   - **`validated` 标记（审查收口 ①）**：上述四个函数新增 `*_checked` 变体返回 `RewriteOutcome { source, validated, validation_note }`。正常路径 `validated = true`；"原模型本就不求值、编辑被放行"这条路径 `validated = false` 且 `validation_note = "the input module did not evaluate before the edit, so the edit was not validated"` —— 调用方（`POST /api/edit`）从此不会把"没验证过的 Ok"读成"已验证"。原有返回 `String` 的函数保留为 `*_checked.map(|o| o.source)` 的薄壳，`aether-app` / `aether-mcp` 既有调用零改动。
   - 用例：`an_edit_on_a_model_that_never_evaluated_says_it_was_not_validated`（坏模型+合法编辑 → `Ok` 且 `validated == false` 带原因；健康模型 → `Ok` 且 `validated == true`、`validation_note == None`）、`a_value_that_cannot_evaluate_is_refused_not_written`。
3. `rewrite_param_value` / `rewrite_step_argument` 写出的字面量**按"向已声明区间内取整 + 逐候选回读"选精度**（mm 仍是 3 位、其它单位 6 位起，必要时 9/12 位或最短往返形式），保证写出的值不会被 `@param` 包络拒绝。
4. `import` 现在对**无法携带**的声明类型显式 `Err` 并点名类别与名字；此前是静默丢弃（审查 F3）。**包含 `@param`**：`import` **不携带 `@param` 声明**，被导入模块里只要有一个 `@param` 就 `Err`（参数属于导入方的参数环境，带进来会与导入方的 `@param` / 设计表 / override 口径冲突）。拒收类别：`@param` / sketch / surface / feature pipeline / PMI / 装配声明。用例：`import_refuses_declarations_it_cannot_carry`、`import_refuses_parameter_declarations`。
5. `append_feature_pipe` 现在会拒绝 `derived`（宏/`for` 产物）管道；除此之外行为不变。
3. AST 新增变体/字段：`Expr::Call` 是**新增枚举变体**，`aether-assembly` / `aether-mcp` 对 `Expr` 的 match 都有 `_` 兜底，`cargo test`/`cargo check` 零改动通过；新字段全部 `#[serde(default)]`，反序列化旧 JSON 不变。
4. 编译期错误面新增：未知数学函数、`if/for` 条件读 `@param`、重复/未定义的宏参数、循环 import、import 重名、抑制链首步、在宏/`for` 产物上做结构编辑、upsert 出非法源码。

### 4.3 是否触碰契约 / 既有断言

- 未改 `aether-contracts`、未新增 RPC/REST（`POST /api/edit` 的挂载属 WP-19.1），未改 `aether-app`。
- **既有测试一条未删、未 `#[ignore]`、未放宽容差**：`crates/aether-lang/tests/` 里 13 个既有文件 `git diff` 为空；`rewriter.rs` 内嵌 7 条单测原样通过；`aether-app` golden 11/0。
- `cargo fmt --all` 只格式化了我改过的 5 个文件（`cargo fmt --all -- --check` 全仓 exit 0）。

---

## 5. 未解决 / 风险 / 需要 Lead 决策的点

**三数口径**：`fixed = 3`（§3 的 #1–#3，真实算术谎言，各有回归用例）；`resolved = 12`（§1 的 12 条动作全部落地且有条目支撑）；`not_covered = 5`（下列 1–5）。

### 5.1 `OPEN-DSL-01` · `if` / `for` 只接受编译期常量（Lead 裁决：维持诚实拒绝）

1. **现在的拒绝原文**（`cargo test … --test wp203_acceptance control_flow_on_a_param`，`--nocapture` 实测）：

   ```
   IF_REFUSAL:  Syntax error at 3:9: 'wall' is a @param, so it cannot decide an `if` / `for` at parse
   time: a design table or the GUI can override it at evaluation time and the same script would then
   need the other branch (folding it here would silently fix the declared default). Drive the
   difference with an expression inside a feature argument, or bind a literal scalar `let` and branch
   on that (snippet: 'if wall > 5.0mm {', suggestion: An `if` condition must be a compile-time constant.)

   FOR_REFUSAL: Syntax error at 3:16: 'count' is a @param, so it cannot decide an `if` / `for` at parse
   time: … (snippet: 'for i in count {', suggestion: A `for` bound must fold from literals
   (`for i in 4`), because a @param value can be overridden at evaluation time.)
   ```

2. **点名式**：报错点名**具体那个 `@param`**（`'wall'` / `'count'`）并说明它**是 `@param` 而不是"不是常量"**、以及为什么（设计表/GUI 的 override 会让同一脚本需要另一个分支，解析期折叠＝把声明默认值偷偷固化）。`parser::const_scalar` 现在拿到 `param_env`，因此能区分"这是个 `@param`"与"这个名字根本没声明"。断言钉死三件事：消息含参数名、含 `@param`、含 `override`（`control_flow_on_a_param_is_refused_instead_of_folded`，同时覆盖 `if` 条件与 `for` 边界）。
3. **真做需要什么**：求值器要从"整脚本一次解析成 `Vec<FeaturePipeline>`、再整段求值"改成**逐语句执行**——AST 需要一个语句序列（含 `if`/`for` 节点本身），求值期按当时的 env（含 override）选分支/定次数，分支里产出的管道再喂给同一个 DAG 缓存；随之 `aether-app`（`/api/evaluate`、`module.features` 的 UI 参数/快照映射）与 `aether-mcp`（`classify_snapshot_body_roles` 按 `module.features` 逐条对齐 snapshot）都要改成读"求值期实际执行的管道序列"。这是架构级改动，不在本 WP / 本波，**跟踪项编号 `OPEN-DSL-01`**。

2. **数学函数只有内建表，没有用户标量函数**：`fn` 定义的是特征宏（展开成管道步），不是标量函数。`fn area(w, h) = w * h;` 这类写法不支持。
3. **`reorder` 的"语义正确"是结构 + 体积证据，不是"顺序敏感的几何差异"**：夹具里两个钻孔可交换，所以只证明了"步全部按新顺序执行、体积不变、span 精确"。要在几何上区分顺序，需要一个顺序敏感的算子对（解析内核里稳定可用的没有），本 WP 未构造。
4. **`import` 只合并 `fn` 宏与标量 `let`，其余声明类型显式 `Err`**（审查 F3 后按**实际行为**重写）：被导入模块若声明 `@param` / sketch / surface / feature pipeline / PMI / 装配声明，`import` 返回 `Err`，**点名类别与名字**（"`1 sketch block(s) (lib_profile)`; `1 feature pipeline(s) (lib_body)`"）并说明原因（这些声明的 span 指向别的文件，带进来会让无损重写器拼错文件）。用例：`import_refuses_declarations_it_cannot_carry`（同时有正对照：只含宏与标量的库仍能导入并真的求值）。早先报告把它写成"显式拒绝"但代码是静默丢弃，**那是不实陈述，已由本条修正**。
5. **OCCT 构建路径未跑**：`crates/aether-mcp/tests/wp_k5_self_healing_noop.rs` 是 `#![cfg(feature = "occt")]`，不在本 WP 判据内。已知风险点：该自愈环依赖 `rewrite_step_argument` 对 mm 字面量输出 `{:.3}` 格式（`server.rs:885` 断言 `radius = 2.000mm`），本 WP 保留了 mm 的三位小数，因此该断言不受影响；但 occt 构建我没有实跑，如实记录。

**附：一个不属于本 WP 但实测发现的数值现象**（不影响判据，记录以免被误读）：同一块板削 3mm 圆角，去掉一个 Ø8 孔后，解析内核报告的圆角去除量从 1049.12 变 1053.25 mm³（差 4.13，约 0.4%），即**圆角去除体积与孔数轻微相关**（边分裂导致）。因此删除步的判据不用"手算闭式体积"，而用更强的**等价性**：`delete(步 k)` 与 `suppress(步 k)` 必须得到同一实体（两条独立代码路径，实测 `rel = 0`）。

---

## 6. 证据索引（`docs/evidence/waves/WP-20.3/`）

| 文件 | 内容 |
|---|---|
| `proven_red.json` | 结构化 proven-red：基线 sha、命令、10 条用例的前后实测与根因、能力缺失的编译期证据 |
| `proven_red_run1.log` | 基线跑红：`0 passed; 10 failed`（含每条 panic 原文） |
| `proven_red_after.log` | 修复后：`10 passed; 0 failed` |
| `acceptance_baseline_compile.log` | 基线 src 上 `--test wp203_acceptance` 的 **30 条编译错误**（能力不存在的证据） |
| `acceptance.log` | 验收套件：`15 passed; 0 failed`（本轮刷新） |
| `open_dsl_01_refusals.log` | `OPEN-DSL-01` 的两条拒绝原文（`if` 条件 / `for` 边界，`--nocapture`） |
| `measurements.log` | `--nocapture` 实测（生产者 `tests/wp203_measurements.rs`，**已提交**）：夹具 594 字节、删除/抑制/重排的字节与体积、依赖审计原文、F1 包络修复前后、DSL 各项体积、`cache_hits`、override 效果、数学函数值 |
| `fmt_check.log` / `clippy.log` | 空 / `Finished`：两道机器门 exit 0 |
| `lang_full.log` | `aether-lang` 全量（default）：**112 passed / 0 failed** |
| `lang_no_default_features.log` | 同一套 `--no-default-features`：**112 passed / 0 failed** |
| `downstream_golden.log` | `aether-app --test golden_cad_benchmarks`：**11 passed / 0 failed** |
