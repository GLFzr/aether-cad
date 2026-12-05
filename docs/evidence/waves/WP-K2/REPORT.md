# WP-K2 报告（DSL 局部选择 + A10 另一半）

> 本 WP：`docs/NEXT_ROUND_PLAN_V3.md` §4.3 WP-K2「DSL 局部选择（B5 真正的解）」以及任务书附带的
> A10 另一半（parser 的 `faces(axis_max)` 固定 `top_k=4`）。基线 `92af7b5`，只提交到 `task/WP-K2`。
>
> **定版（2026-12-06，Lead 冻结指令）**：本分支已冻结，**不再追 `master`**；冻结后 master 的推进与
> 合并冲突由 Lead 在主树合并时处理。冻结时 tip 的判据复核（当前树、`raw/freeze_*.log`）：
> `aether-lang --test wp_k2_local_selectors` = **4/4 passed**（三条完成判据 + 参数校验）；
> `aether-kernel --features occt --test wp_k2_selector` = **6/6 passed**（两后端极值集/球选择/负半径）。
>
> **三个数（按 V3 §1 报数规则）**：`fixed = 3 / 4`、`resolved = 3 / 4`、`not_covered = 1`
> （`within_box`：契约无 `WithinBox` 变体，写范围外，见 §5）。三条完成判据全部通过（§2）。

## 1. 做了什么（逐条对应 §4.3 WP-K2 动作）

1. **DSL 暴露契约已有的局部选择谓词**（`crates/aether-lang/src/parser.rs`）：
   - `within_sphere([x, y, z], r)` / `within_sphere(center = [...], radius = r)` → `SemanticPredicateContract::WithinSphere`。
     中心与半径按**长度**字面量解析（mm 默认，cm/m/in 换算；角度/质量/应力字面量与式子是编译错误）；
     中心必须有限、半径必须有限且 `> 0`。
   - `normal_parallel(+Z)` / `normal_parallel(-X)` / `normal_parallel(axis = +Z)` / `normal_parallel([0,0,1])`
     → `NormalParallel`（与既有 `normal ~ +Z` 同语义：单侧外法向、5°）。轴非 x/y/z 或零向量是编译错误。
   - `within_box(min, max)`：**未实现**——`aether-contracts` 的 12 个谓词变体里没有 `WithinBox`，
     契约与两个后端都不在本 WP 写范围内；DSL 现在对它给出**显式拒绝**（不是静默 no-op，见 §5）。
2. **参数非法的显式拒绝**：`radius <= 0` / 非有限中心 / 非 x/y/z 轴 / `top_k <= 0` 或非整数 → 编译期错误；
   两个 selector 后端同时把 `WithinSphere` 的 `radius <= 0` 与 `top_k = 0` 之外的越界输入当 `Err`
   （解析后端原先没有校验、OCCT 原先把负半径注释成「空球」）。
3. **A10 另一半**（两后端 `AxisExtreme` + parser 默认值）：
   - parser 对 `axis_max(+Z)` / `axis_min(+Z)` **不再写死 `top_k = 4`**，默认写哨兵 `top_k = 0`；
   - 两个后端的 `apply_extreme` 把 `top_k = 0` 解释为「**真极值集**：与最大投影分并列（selector 自身 1e-3 并列阈值）的全部元素」，
     与现有「按面积/长度降序破并列」规则一致；显式 `top_k >= 1` 保留原 top-k 语义；
   - 结果：`faces(axis_max(+Z))` 在盒+孔上是 **1 个顶面**（旧行为 = 顶面+3 侧面）；而
     `edges(convex && axis_max(+Z))` 仍是**并列的 4 条顶棱**（既有圆角/倒角惯用式不回归）。
4. **evaluator**：检查后**无需改动**——`Expr::Selector` 早已被求值器原样透传给 `query_selector`/特征操作，
   缺的只是 parser 生成这些谓词。端到端接线由 `local_selector_is_available_in_dsl` 钉住（模型真跑出网格与体积）。

## 2. 完成判据自检（逐条：判据 / 实测 / 命令 / 结论）

| # | 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `within_sphere_narrows_to_8_edges` 绿（盒+孔，球选择器选出 8 条边，与 OCCT 一致） | `test ... ok`；解析侧 15→8（6 条直线边中点闭式 + 2 条 2π·12 圆棱）；两后端同 8 条、直线中点一致、圆棱长度 1e-3 相对内一致 | `cargo test -j 1 -p aether-lang --test wp_k2_local_selectors within_sphere_narrows_to_8_edges`；跨后端：`cargo test -j 1 -p aether-kernel --features occt --test wp_k2_selector`（`occt_backend::within_sphere_narrows_to_8_edges_on_both_backends ... ok`） | 通过 |
| 2 | `local_selector_is_available_in_dsl` 绿 | `test ... ok`：`edges(convex && within_sphere(...))` 圆角模型（体 399,790.35 mm³，8 棱窗口）与 `faces(normal_parallel(+Z))` 抽壳模型（73,068 mm³ 闭式）都端到端求值成功 | `cargo test -j 1 -p aether-lang --test wp_k2_local_selectors local_selector_is_available_in_dsl` | 通过 |
| 3 | `faces_axis_extreme_returns_extreme_faces_only` 绿（A10 另一半；盒+孔期望 1 个顶面） | `test ... ok`：parser 默认输出 `top_k = 0`；盒+孔 `query_selector` 返回 1 个 `z = 50` 顶面（面积≈7549.47，8000−π·144±10）；显式 `top_k = 4` 仍返回 4；盒的 `edges(axis_max(+Z))` 仍 4 条并列顶棱 | `cargo test -j 1 -p aether-lang --test wp_k2_local_selectors faces_axis_extreme_returns_extreme_faces_only` | 通过 |
| 4 | 三条都有 proven-red（基线 master 上红） | 基线 `92af7b5`：4/4 lang 测试红（`Unknown selector predicate 'within_sphere'`；`top_k` 断言 4≠0）；kernel 默认 2 红 / occt 变体 4 红（`top_k=0`→空集、负半径→`Ok([])`）。详见 `proven_red.json`（含 raw 日志） | `cargo test -j 1 -p aether-lang --test wp_k2_local_selectors`（基线）；kernel 两变体 | 通过 |
| 5 | `cargo test -j 1 -p aether-lang -p aether-kernel` + occt 变体全绿；既有测试一个不少 | 5 次全量套件（合并 `master`=`63d963c` 后复跑，merge commit `e43f26a`，见下表）合计 **348 passed / 0 failed**；既有测试文件 0 改动、0 删除、0 放宽 | `docs/evidence/waves/WP-K2/raw/postmerge_*.log` | 通过 |

全量套件（最终 master `63d963c` 合入后复跑，`raw/deliver_*.log`）：

| 套件 | 命令 | passed | failed |
|---|---|---|---|
| aether-lang（默认） | `cargo test -j 1 -p aether-lang` | 33 | 0 |
| aether-kernel（默认） | `cargo test -j 1 -p aether-kernel` | 83 | 0 |
| aether-lang `--features occt` | `cargo test -j 1 -p aether-lang --features occt` | 33 | 0 |
| aether-kernel `--features occt` | `cargo test -j 1 -p aether-kernel --features occt` | 112 | 0 |
| aether-kernel-occt（改动的 selector） | `cargo test -j 1 -p aether-kernel-occt` | 87 | 0 |
| app 回归（既有 DSL `axis_max` 用户） | `cargo test -j 1 -p aether-app --test capability_boundary_eval --test golden_cad_benchmarks --test wp_d1_mass_properties` | 1+11+4 | 0 |

（合并前在本 WP 自身基线 `92af7b5` 上的同 5 套件合计 318 passed / 0 failed，见 `raw/green_*.log`；
中间一轮 `fe48a35` 合并为 348，最终 `9af3f97` 合并同样 348 —— 差异全部来自 master 合入的新测试，
本 WP 的 3 个新测试在每套数字里都存在。）

另：`cargo fmt --all -- --check` 通过；`cargo clippy --all-targets -- -D warnings` 在
`-p aether-lang -p aether-kernel -p aether-kernel-occt` 默认与 `--features occt` 两种构建下均为 0 警告
（合并 master 后复跑同样为 0，见 `raw/postmerge_clippy_*.log`、`raw/postmerge_fmt_check.log`、`raw/final_clippy_*.log`、`raw/final_fmt_check.log`、`raw/final_clippy_*.log`）。

**合并 master（收尾，已按 Lead 指令冻结）**：`fe48a35`（WP-S7/WP-S12/WP-I5 等）→ merge `5e69f88`；
随后 `9af3f97`（WP-I10 等）→ `136cd2f`，`63d963c`（WP-S12 lint）→ `e43f26a`，最后 `e306129`（WP-K4）→ `008adce`。
合并均无冲突；每轮合并后上述套件、Gate-S draft 用例（`gate_s_draft_case_run.json` 按 post-merge 构建为
pass/pass/pass）与 app 回归复跑通过。Lead 发出冻结指令后**停止继续追 master**，冻结时只复核三条判据测试：
`wp_k2_local_selectors` 4/4、`wp_k2_selector --features occt` 6/6（`raw/freeze_*.log`）。
说明：冻结前最后一次全量重跑曾出现编译器 `os error 112` / 链接器 `LNK1108` 失败，经查是构建盘写满
（`G:` 100%），清理本 WP 的 `incremental` 后判据用例复跑全绿；产品代码与测试代码在该次故障前后未改动。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

- **red commit**：`92af7b5b0add84269c9bec23d3a12bd7353e6ac6`（`master` 基线；产品源码未改，只有本 WP 新测试文件存在）。完整记录：`docs/evidence/waves/WP-K2/proven_red.json`。
- `within_sphere_narrows_to_8_edges` / `local_selector_is_available_in_dsl`：基线红 ——
  `CompilerDiagnostic { message: "Unknown selector predicate 'within_sphere'" }`（DSL 无法表达契约的球域谓词）。
- `faces_axis_extreme_returns_extreme_faces_only`：基线红 —— `assertion left == right failed: ... frozen 4 (A10) — left: 4, right: 0`。
- 两后端 kernel 用例：`top_k = 0` 基线返回空集（`the box's +Z extreme set is the single top face, got []`），
  `WithinSphere radius_mm = 0` 基线 `Ok([])`（解析侧）/ OCCT 亦然。
- **产品级 proven-red（Gate-S v2 仪器实跑）**：同一批 3 条 Gate-S draft 用例在无 WP-K2 的 master 构建上
  `refused / lie / lie`，其中 A10 用例实测 `volume_after_mm3 = 35,279.99999999998`（应为 73,068）——
  正是 register A10 记录的 LIE；在本 WP 构建上 `pass / pass / pass`。
  证据：`raw/gate_s_draft_case_run_baseline.json`（基线，`binary=G:/newcad/target/debug/aether-app.exe`，master 构建）
  与 `raw/gate_s_draft_case_run.json`。

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

改动（`git diff --stat`：3 个产品文件 +433/−49；新增 2 个测试文件 + 3 份证据）：

| 文件 | 类型 | 内容 |
|---|---|---|
| `crates/aether-lang/src/parser.rs` | 改 | `within_sphere` / `normal_parallel` 谓词、参数校验、`within_box` 显式拒绝；`axis_max`/`axis_min` 默认 `top_k = 0` 极值集哨兵 + 显式 `top_k`；文档化哨兵常量 |
| `crates/aether-kernel/src/selector.rs` | 改 | `apply_extreme` 支持 `top_k = 0` 极值集（与 OCCT 一致）；`WithinSphere` 参数校验（半径≤0/非有限中心 → `Err`）；模块文档 |
| `crates/aether-kernel-occt/src/selector.rs` | 改（仅语义对齐） | `apply_extreme` 同款极值集语义；`WithinSphere` 半径≤0 从「空球」改为 `Err`；模块文档 |
| `crates/aether-lang/tests/wp_k2_local_selectors.rs` | 新增 | 4 个测试（三条完成判据 + 参数校验），DSL 端到端 |
| `crates/aether-kernel/tests/wp_k2_selector.rs` | 新增 | 默认 3 个 + occt 变体 3 个（两后端极值集/球选择/负半径） |
| `docs/evidence/waves/WP-K2/{proven_red.json, REPORT.md, gate_s_case_draft.json, gate_s_draft_case_run*.json, raw/}` | 新增 | 四件套证据 |
| `docs/evidence/gate_s/case_change_records/WP-K2.json` | 新增 | 3 条**新增** Gate-S 用例记录（additive only；`tools/gate_s/**` 未改） |

- **既有测试**：0 个被修改、删除、跳过或放宽；`baseline_changes/ledger.jsonl` **无需新增条目**（没有期望值变更）。
- **契约**：未触碰 `crates/aether-contracts/**` 与 `docs/evidence/T15.0b_contract.md`。`top_k = 0` 是
  parser 内部哨兵（契约的 `top_k: usize` 未定义语义）；显式 `top_k = 0` 被 parser 拒绝，用户不可写出，
  「extreme set」语义同时写进两个后端 selector 的模块文档。
- Gate-S：`tools/gate_s/**` 未修改；draft 3 条用例经仪器自身的 `load_cases`/`judge`（只读调用）实跑。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **`within_box` 未交付（not_covered）**：计划行声称「契约已有、OCCT 已实现」，但 `aether-contracts`
   的 `SemanticPredicateContract` 只有 `WithinSphere`，全仓无任何 `WithinBox`/`within_box` 实现；
   加变体需改契约 + 两后端，超出本 WP 写范围（红线 3）。DSL 现对它给出显式拒绝（不再静默 no-op）。
   **需要 Lead 决策**：(a) 接受本条 defer（记 not_covered），或 (b) 授权一个契约 v3.x 增补 + 两后端小 WP。
2. **哨兵表示需要追认**：A10 修复用的是 `top_k = 0` = 极值集。这是 `usize` 字段上的 WP 级语义决定，
   契约本身未定义 `top_k` 语义；若 Lead 希望它是契约显式条款（例如新增 `AxisExtreme::ExtremeSet` 或布尔字段），
   需要契约变更（本 WP 不做）。
3. **局部选择参数只支持字面量**：`within_sphere` 的 center/radius 在 parse 期生成谓词，不能引用 `param`
   或表达式（AST 的 `Expr::Selector` 承载已实例化的契约谓词）。若要参数驱动（如 `within_sphere([0,0,param_z], r)`），
   需要 AST/契约层改造，属后续 WP。
4. **`axis_max`/`axis_min` 的轴解析仍是旧宽松行为**（未知轴名静默落成 +Z，`parse_axis_vec` 遗留）；
   本 WP 只对**新增**的 `normal_parallel` 做了严格拒绝。收紧旧路径可能改变既有模型，建议单列小 WP。
5. **Gate-S 仅覆盖 default 构建**：OCCT 的 shell 开面体积不是解析闭式 73,068（带孔解析抽壳属 WP-K10），
   因此 draft 不做 both-build；OCCT 侧以单元测试覆盖语义一致性。
