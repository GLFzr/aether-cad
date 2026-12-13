# WP-20.3 独立审查报告 · 双向 AST 重写器 v2 & `.aether` DSL v2

- 被审 HEAD = **`9607533`**（含参数化控制流诊断增量的复核）；审查起点 `22fcb5b`，基线 `8cbc5bb`。
- 审查方式：独立无记忆代理，只认 `git diff`、源码与**现场命令实测**。本文所有数字均为本人亲手跑出，未引用实现方日志作为结论依据。
- 环境：Rust 1.99.0，`CARGO_TARGET_DIR=G:/newcad/target/wt/wp-20-3`，`RUST_TEST_THREADS=1`，`cargo -j 1`（clippy `-j 2`）。
- 结论：**有条件可信**（2 条必须修的文档/边界问题，见 §8）。

---

## 1. 写域与红线

```
$ git diff --name-only 8cbc5bb..9607533
crates/aether-lang/src/{ast,evaluator,lexer,parser,rewriter}.rs
crates/aether-lang/tests/{wp203_acceptance,wp203_proven_red}.rs
docs/evidence/waves/WP-20.3/**（13 个文件）
```

- **写域 100% 合规**，无越界。
- **红线零改动**：`sketch.rs`、`tolerance.rs`、`lib.rs`、`crates/aether-math`、`Cargo.*`、前端、`tools/gate_s/**`、`aether-app`/`aether-mcp`/`aether-contracts` 全部 `git diff --name-only` 无输出。
- `parser.rs` 虽被大改（+1324 行），但 `upper_tol` 相关代码只是**移动**不是删除（基线 9 处 / HEAD 9 处），`tolerance.rs` 零改动。

## 2. 既有断言零放宽

- `git diff 8cbc5bb..9607533 -- crates/** | grep -E "^\-.*(assert|assert_eq|assert_ne|debug_assert)"` → **无匹配**。
- `^\-.*(EPS|1e-|1\.0e-)` → **无匹配**。
- `crates/aether-lang/tests/` 只有 2 个**新增**文件（+935 行）：基线 15 个文件 / HEAD 17 个，**15 个既有测试文件 `git diff` 全部为空**。（REPORT §4.3 写的"13 个既有文件"数目不准，实为 15。）
- `rewriter.rs` 内嵌 `#[cfg(test)]` 段与基线 **逐字节相同**（`diff` 两份 372 行片段，无差异）。
- `grep -rn "#\[ignore\]" crates/aether-lang/` → **空**。

## 3. 三条算术谎言（亲手复现）

方法：`git worktree add --detach` 出 `8cbc5bb` 独立树，只把 `wp203_proven_red.rs` 拷进去（该测试只用基线已有 API），独立 target dir 跑。

```
$ cargo test -p aether-lang --test wp203_proven_red      # 基线 8cbc5bb
EXIT=101   test result: FAILED. 0 passed; 10 failed
```

| # | 基线实测 | 期望 | 相对误差 |
|---|---|---|---|
| 1 `rewrite_param_value(2.0in → 25.4)` | **19999.959999999995** | 5080 | 2.937 |
| 2 `rewrite_step_argument(width=2.0in → 25.4)` | **129032.000000000000** | 5080 | 24.40 |
| 3 裸 `param depth` 编辑到 500mm | **17000**（= 20×**170**×5） | 50000 | 0.66 |

HEAD 实测（本人探针，`--nocapture`）：

```
[A1] "param len_in = 1.000000in;"   volume = 5080.000000000000
[A2] volume = 5080.000000000000
[A3] synthetic bounds min=0.1 max=170 declared=false/false
[A3] "param depth = 500.000mm;"     volume = 50000.000000000000      ← 不再静默夹取
[A3+] 显式声明 max=60 时仍夹取 → "param d = 60.000mm;"               ← 夹取能力没被一并删掉
```

**根因判断（重要）**：不是"把 mm 值又乘了一次 25.4"。真实根因是**写回边界缺一次单位换算**——编辑面（GUI/CLI/`POST /api/edit`）说 mm，写盘时却把 mm 数值直接配上字面量自己的单位后缀。25.4 这个倍数只是本夹具的巧合（25.4 mm 恰好等于 1 in）；#1 走的是另一条路径（先按 in 单位的界夹取 → 3.937in），倍数是 3.937 而非 25.4。实现方 REPORT §3 的表述("把 mm 数值配 `in` 后缀写出")与实测一致。

**是否根本修**：是。`to_declared_unit` / `from_base_units` / `literal_unit` 三个换算器覆盖了 `DirectLiteral`、`SingleParamRef`、`CompoundExpression` 与 `rewrite_param_value` 全部四条路径（CompoundExpression 的 delta 也改成按字面量单位写），`clamp_to_declared_bounds` 复用了 `ast.rs` 里 S08 就写明的 `min_declared/max_declared` 契约，而不是新造特例。**但边界未闭合**，见 §7 F1。

## 4. 无损重写

自建夹具：CRLF 行尾、`/* */` 块注释跨行、tab 缩进、行尾空格、行尾 `// bore a` 注释、首尾注释。

| 项 | 实测 |
|---|---|
| 未触及区间逐字节相同（delete） | 最长公共前缀 306 B / 最长公共后缀 96 B；**中间是一次连续删除 82 B、插入 0 B**；被删区块恰好是 `\t|> drill_hole(... diameter = 8.0mm ...)`，不含 `// bore a`、不含下一次 `fillet` |
| `suppress` | `delta_len = +1`，唯一变化是插入 `~`（前缀 393 / 后缀 91 相同） |
| `unsuppress` | `restored == SRC` **逐字节还原** |
| `reorder [0,2,1,3]` | 把每步文本换成占位符后，**骨架（缩进/`|>`/注释/行尾）与原串完全相同**；算子序 `[extrude,drill_hole,drill_hole,fillet]`；体积 `204897.778649697` 原值不变（rel < 1e-12） |
| 定点性 | `delete → parse → suppress → parse → unsuppress` 回到 `delete` 后的同一串：`true` |
| 依赖审计 | `cannot delete step 0 of pipeline 'plate': it is the base solid of the chain and 3 downstream step(s) consume it — step 1 'drill_hole', step 2 'drill_hole', step 3 'fillet'. …` 与 `cannot delete pipeline 'Housing': … 1 statement(s) still reference — let Pocket step 0 (boolean_subtract): argument 'base'` |
| 审计"不删任何东西" | 成立：API 是 `&str -> Result`，纯函数、无文件 IO；拒绝路径返回 `Err`，源串不可能被改（探针断言原串不变 = `true`） |
| 自解析守卫 | `upsert` 传 `"1.0mm)"` → `Err("the rewrite produced source that does not compile: …")`；`append_feature_pipe("|> fillet(")` → `Err`；对 `extrude()` 空参数表做 upsert → `Err`（说明守卫真的在拦，而不是放行坏文本） |

## 5. DSL v2 真求值（每个都是本人跑出的数）

| 语法 | 实测 |
|---|---|
| 标量 `let` | `half = side*0.5 + 2.0mm`（side=20）→ 体积 **4800** = 24×40×5 |
| `sqrt` / `sin(deg)` / `cos` / `atan2` / `pi` | 体积 **6000** = 20×60×5；`scalars` 保持 AST 形态（`Call{sqrt,…}`、`Call{sin,[Number{30, Degree}]}`），**未在解析期折叠** |
| `if / else` | 体积 **1200**，只走一个分支 |
| `for` | 名 `["boss_0","boss_1","boss_2"]`，体积 **[100, 200, 300]** |
| `fn`（默认参数） | 体积 **800** = 20×10×4 |
| `fn`（具名参数） | `pad(len=30mm,d=2mm)` → 体积 **600** = 30×10×2 |
| `import` | 宏 `["stud"]` 合入，体积 **768** = 8×8×12 |
| 未知函数 | 报错并列出支持清单 |
| `if`/`for` 读 `@param` | 两条都**点名**：`'wall' is a @param, so it cannot decide an if/for at parse time: … can override it at evaluation time …` / `'count' is a @param …`；未声明名走另一句 `'mystery' is not a literal constant here …`；字面量标量仍正常折叠（`features=["p"]`） |

## 6. 缓存真实性

本人 3 步管道夹具（不是验收夹具）：

```
[C1] first : cache_hits=0 kernel_calls=3 snapshots=3
[C2] second: cache_hits=3 kernel_calls=0
[C3] third : cache_hits=3 kernel_calls=0
[C4] 改一个参数后: cache_hits=1 kernel_calls=2      ← 只重算受影响步
```

`cache_hits` 等于**实际执行的步数**（验收夹具 4 步 → 0→4），第三态与"改一步只失效下游"证明它是按 `step_index + 实参哈希` 的**真实增量缓存**，不是硬编码常量：`evaluator.rs:426` 比对 `cached.step_hash == step_hash` 才计 hit，miss 才 `kernel_calls += 1`。

## 7. 破坏性验证（3 组，全部红→绿）

| 组 | 变异 | 退出码 / 结果 | 还原后 |
|---|---|---|---|
| D1 | 去掉单位换算（`format_literal(new_value, unit)`、`converted = new_value`） | `EXIT=101`，`0 passed; 2 failed`；literal 回到 **129032**，param 报 `default value 3.937008 is outside the declared max 3.937007874`（两条独立机制都红） | `git status` 干净 |
| D2 | 去掉 `finish` 自解析闸（直接 `Ok(after)`） | `EXIT=101`，`0 passed; 1 failed`；`upsert("1.0mm)")` 变成 **`Ok(坏源码)`** | 干净 |
| D3 | 关掉依赖审计（`if steps.len() > 1` / `if !referrers.is_empty()` → `false`） | `EXIT=101`，`0 passed; 2 failed`（两个审计用例同时红） | 干净 |

## 8. 机器门与复跑（HEAD `9607533`，探针已删除后的干净树）

```
cargo fmt --all -- --check                                  EXIT=0（输出 0 字节）
cargo clippy -j 2 -p aether-lang --all-targets -- -D warnings EXIT=0
cargo test -j 1 -p aether-lang                              EXIT=0  112 passed / 0 failed
cargo test -j 1 -p aether-lang --no-default-features        EXIT=0  112 passed / 0 failed
cargo test -j 1 -p aether-app --test golden_cad_benchmarks  EXIT=0  11 passed / 0 failed
```

## 9. 增量复核（`22fcb5b..9607533`，参数化控制流诊断）

- 断言**确实更严**：旧码是 `text.contains("override") || text.contains("constant")`（一条宽匹配即可过），新码是**三条同时**：含参数名、含 `@param`、含 `override`；并新增 `for` 边界用例，要求 `count` / `@param` / `override` 三者同时出现。
- `const_scalar` 新增 `param_env` 参数并在 `Ident` 分支里区分"是 `@param`"与"名字没声明"——实测两者文案不同，不会互相冒充。
- 该增量只动 `parser.rs` + 验收用例 + 证据，未触碰 `rewriter.rs`，不影响 §3–§7 的结论；已按 Lead 要求重跑两构建（112/112）。

## 10. 发现（按严重度）

**F1（真实缺陷，建议修）· 单位取整可越过已声明界，重写器返回"能解析但不可求值"的模块。**
```
[R1] rewrite_param_value(2.0in, max=100mm, 100.0) → "param len_in = 3.937008in;"
[R1] 求值 → Err("default value 3.937008 is outside the declared max = 3.937007874015748 (Unit Inch)")
```
`clamp_to_declared_bounds` 在**换算后**夹取，`format_literal` 再把它**取整到 6 位小数**（3.937007874… → 3.937008），于是字面量比界大 2×10⁻⁷ mm。`finish` 只重新解析、不重新求值，所以放行。这正是本 WP 要消灭的"返回的东西和你以为的不一样"那一类。修法：格式化后按同一单位反解并二次夹取（或让夹取在**取整后的十进制表示**上做）；至少补一条回归用例。

**F2（报告不实，建议修）· REPORT §2 引用的实测数字与随包证据不符。**
REPORT §2 写 `delete: len 431 -> 356 (delta 75)`；随包 `measurements.log` 写 `len 427 -> 342 (delta 85)`；验收夹具本体又是 **594 B**。三处互不相同——§2 那段是旧夹具的残留引文。结论（prefix identical / suppress +1 / restored 逐字节）本身**经我独立验证为真**，但"引用证据"应当与证据一致。

**F3（措辞不实 + 无用例）· `import` 对草图/特征管道是"静默丢弃"，不是"显式拒绝"。**
探针：库文件同时有 `sketch plate{}` 与 `let hidden = extrude(...)`，`import` 后 `features=["p"] sketches=[] macros=["stud"]`，**无任何 error**。REPORT §5 第 4 条写成"显式拒绝合并"，与行为不符；且无回归用例。按本 WP 自己的标准（不悄悄做事），这里应报诊断，或至少把措辞改成"静默忽略并在报告里明说"。

**F4（证据陈旧，建议修）· `acceptance.log` 里的编译器警告在当前 HEAD 已不存在。**
该 log 含 `unused_assignments`（parser.rs:792）与 `dead_code: macro_decl_by_name` 两条 warning；而 HEAD 上 `clippy -D warnings` 通过。说明此 log 早于最终源码，属于陈旧证据（结论 10 passed 仍成立，我已复跑）。

**F5（可复现性）· `measurements.log` 的生产者 `tests/wp203_measure.rs` 未提交**，从仓库无法复现该日志。我用自建探针复现了其中全部事实，因此不影响结论，但证据链应自带生产者。

## 11. 三数（3 / 12 / 5）与 §5.1 判定

- `fixed = 3`：**名实相符**，三条我都亲手在 `8cbc5bb` 跑红、在 `9607533` 跑绿，且 D1 反向验证过。
- `resolved = 12`：**名实相符**——5 个重写动作 + 6 项 DSL + 1 项缓存，每一项都有同名验收用例且我复跑通过。
- `not_covered = 5`：5 项**都有理由**；但只有第 1 项有钉死用例（`control_flow_on_a_param…`）、第 3 项有体积等价证据；第 2、4、5 项**只有理由没有用例**（第 4 项还措辞不准，见 F3）。报告没有声称它们有用例，故不算撒谎，但"5 项都带理由与用例"这一说法不成立。
- **§5.1 判定：诚实拒绝，不是把能力缺失包装成设计。** 依据三点：① 拒绝是**响亮且点名**的（报出参数名、说明它是 `@param`、说明 override 会改变结论、并给出两条可行替代写法）；② 拒绝有原理（解析期折叠 + 运行期 override = 新谎言）；③ 报告**写清了真做需要什么**（求值器从"整脚本 `Vec<FeaturePipeline>`"改成逐语句执行、AST 需要语句序列、`aether-app`/`aether-mcp` 的 `module.features` 读取面要跟着改成"实际执行的管道序列"），并给了跟踪项编号 `OPEN-DSL-01`。
  它**确实**是能力缺口（分支/循环不能随参数变化），但缺口被明码标价而不是伪装成特性——这正是本条判据要区分的东西。

## 12. 签发条件

**有条件可信。** 必须先处理：

1. **F1**：修掉"取整越过已声明界"（或加二次夹取），并补一条回归用例；否则重写器仍会返回**不可求值**的模块。
2. **F2**：把 REPORT §2 的引文换成随包证据里的真实数字（或重跑并刷新 `measurements.log`），使"报告 ↔ 证据"一致。
3. **F3**：把 `import` 的措辞改为事实（静默忽略），或改成显式诊断并补用例。
4. **F4/F5**：刷新 `acceptance.log`；把 `wp203_measure.rs` 提交进仓库（或删掉该 log 改用可复现的验收输出）。

复跑命令与退出码见 §8；三条算术谎言、无损重写、依赖审计、自解析守卫、缓存真实性**全部经独立实测确认**，无阻塞项。

---

## 核销（closure）· 被审 HEAD = `baf7411`

以下每条都是本人在 `baf7411` 上现场实测（探针跑完即删，提交时工作树干净）。原 §1–§12 的结论原样保留。

**F1 已关闭。**
- 我给的入参 `(2.0in, max=100mm, 100.0)`：写入 `param len_in = 3.937007874in`，反读 `3.937007874000 ≤ max 3.937007874015748`，求值 **100.000000000 mm**，体积 `19999.99999992`（rel 4e-12）。
- **求值闸是真的，且不限于我报的那一例**：`rewrite_step_argument(diameter = -4.0)` → `Err("… does not evaluate …: must be a finite positive dimension")`；`distance = 0.0` → `Err`；`upsert_feature_args(distance = "-1.0mm")` → `Err`。同一 API 的合法编辑（`distance = 6.0`）正常通过并求值。
- **免罪条款与它宣称的一致**：原模型本就不求值（`diameter = -4.0mm`：解析过、求值被拒）时，编辑返回 `Ok("param w = 30.000mm;")`，不把已有错误算到编辑头上；而同一类不可求值编辑落在健康模型上仍然 `Err`。两侧都实测。

**F2 已关闭。** 唯一夹具 `tests/support/wp203_fixtures.rs` = **594 B**；`delete: 594 -> 512 (delta 82)`、`prefix identical = true`、`tail identical = true`；REPORT §2、`measurements.log`、我本机复跑**三处同数**；旧 `431 → 356` 已在报告里显式标注作废。

**F3 已关闭（选 a：显式 Err，且不是一刀切）。**
- 几何库导入被拒并点名：`… declares 2 that this import cannot carry … 1 sketch block(s) (p); 1 feature pipeline(s) (body) …`。
- **纯宏 + 标量库的正对照仍然成功**：`features=["pin"] scalars=["k"]`，体积 **128**（= 8×8×2）。没有用"拒绝一切 import"换绿。

**F4 已关闭。** `cargo test -p aether-lang --test wp203_measurements` 已提交、可复跑、exit 0，输出与 `measurements.log` 逐行同数（含 `F1 envelope` 一行）；`acceptance.log` 刷新为 **13 passed / 0 failed**。

**复核后的机器门（`baf7411`，探针已删）**

```
cargo fmt --all -- --check                                   exit 0
cargo clippy -j 2 -p aether-lang --all-targets -- -D warnings exit 0
cargo test -j 1 -p aether-lang                               116 passed / 0 failed
cargo test -j 1 -p aether-lang --no-default-features         116 passed / 0 failed
cargo test -j 1 -p aether-app --test golden_cad_benchmarks    11 passed / 0 failed
```

**结论更新**：原 §12 的四条签发条件**全部满足**。审查意见由「有条件可信」更新为「**可信**（限本 WP 判据范围；§5 的 5 项 not_covered 仍是已知边界，按 `OPEN-DSL-01` 等跟踪项管理）」。

**残余观察（不阻塞，供下一波参考）**
1. 求值闸对"原模型本就不求值"的模块自动放行——这是刻意的免罪设计，但也意味着**已损坏模型上的编辑不再被校验**。建议将来在返回结构里带一个显式标记（如 `validated: false`），把"放行"和"验证通过"区分开，而不是都表现为 `Ok`。
2. `import` 现在把 `@param` 也计入"不可携带"（读 `parser::unsupported_import_declarations` 的 `params` 分支可知），比 F3 要求更严；语义自洽（宏引用导入文件的参数本就求不出值），但属**行为收紧**，建议在 REPORT §4.2 的行为变更清单里补一行。
3. `format_literal_inside` 的候选阶梯以"最短往返形式 `{value}`"兜底；极少数取值会写成长字面量（如 `3.9370078740157483in`），正确性不受影响，仅是美观问题。

---

## 核销（closure 2）· 被审 HEAD = `e291045`

三点全部现场核过（探针跑完即删，提交时工作树干净）。

**① 薄壳与零行为变化：3/4 成立，`upsert_sketch_block` 是**有意的行为收紧**。**
`rewrite_param_value` / `rewrite_step_argument` / `upsert_feature_args` 三处是纯壳（`checked(...).map(plain)`），实测 `plain == checked.source`。**`upsert_sketch_block` 不是**：本提交把结尾的 `Ok(out)` 换成 `finish_evaluable(src, out)`，实测把一个轮廓不闭合、但仍能解析且条目数不变的草图块写回去，现在返回
`Err("the rewrite produced a module that does not evaluate …")`，而在 `baf7411` 上同一路径只做"重新解析 + 条目数核对"就 `Ok` 返回。这属于收紧而非暗改——§4.2 行为变更第 2 条本来就把 `upsert_sketch_block` 列入求值闸覆盖，此前代码其实没跟上，本提交补上了。
`aether-app` / `aether-mcp` / `aether-contracts` 在 `8cbc5bb..e291045` 全区间**零改动**（`git diff --name-only` 无输出），下游 golden 11/0。

**② `validated` 不是恒 false。** 健康模型上四个 `*_checked` 入口全部 `validated = true`、`validation_note = None`（param / step-arg / upsert-args / upsert-sketch 逐条实测）；坏的输入模型（`base = GhostPart` 未解析引用）→ `validated = false` 且 note 原文 `the input module did not evaluate before the edit, so the edit was not validated`。

**③ `import` 拒收类别表与代码一致（6 类）。** `parser::unsupported_import_declarations` 恰好六个分支：`@param` / sketch / surface / feature pipeline / PMI / 装配（parts + mates），与 §4.2 第 4 条列的六类逐一对应。行为上实测到三类：只有 `@param` 的库 → `declares 1 …`；sketch + pipeline 的库 → `1 sketch block(s) (p); 1 feature pipeline(s) (body)`；装配 + pipeline 的库 → `declares 2 …`。`surface` 与 PMI 我没构造出合法夹具，只做代码级确认。

**`e291045` 机器门**：`fmt` exit 0、`clippy -D warnings` exit 0、`cargo test -p aether-lang` **118/118**、`--no-default-features` **118/118**、golden **11/0**。

**结论：核销 2 关闭，WP-20.3 至此关账。** 唯一需要调用方记住的一点：`upsert_sketch_block` 的 `String` 版不再保证"总能拿到文本"，依赖这一点的调用方应改用 `*_checked` 并检查 `validated`。
