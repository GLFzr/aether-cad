# WP-K2 报告（DSL 局部选择 + A10 另一半 + 契约 v3.3 WithinBox）

> 本 WP：`docs/NEXT_ROUND_PLAN_V3.md` §4.3 WP-K2「DSL 局部选择（B5 真正的解）」以及任务书附带的
> A10 另一半（parser 的 `faces(axis_max)` 固定 `top_k=4`）。基线 `92af7b5`，只提交到 `task/WP-K2`。
>
> **解冻增补（Lead D-025 / D-026）**：首版冻结后 Lead 授权契约 v3.3「只增不改」并追认 `top_k = 0`
> 极值集哨兵：补齐 `within_box`（13/13 谓词）、补两条审查披露测试（含孔件极值集 5 边、`axis_max`
> 未知/零轴收紧），本报告与 `proven_red.json` 已同步。
>
> **定版（2026-12-06，Lead 解冻增补后重新冻结）**：本分支**不再改动、不再追 `master`**；冻结后 master 的
> 推进与合并由 Lead 在主树处理。**产品/测试 commit = `23c4fb5`**（契约 v3.3 + parser + 两后端 + 测试），
> 其后的证据 commit 即定版 tip。冻结时判据复核（`raw/final2_*.log`）：
> `aether-lang --test wp_k2_local_selectors` = **5/5 passed**（4 条完成判据 + 参数校验）；
> `aether-kernel --test wp_k2_selector` = **6/6 passed**；
> `aether-kernel --features occt --test wp_k2_selector` = **12/12 passed**（两后端极值集/球/盒选择/负参数/披露）；
> `cargo test -j 1 -p aether-lang -p aether-kernel` = **120 passed / 0 failed**；6 套件合计 **378 / 0**。
>
> **三个数（按 V3 §1 报数规则）**：`fixed = 4 / 4`、`resolved = 4 / 4`、`not_covered = 0`。

## 1. 做了什么（逐条对应 §4.3 WP-K2 动作 + Lead 解冻指令）

1. **DSL 暴露局部选择谓词**（`crates/aether-lang/src/parser.rs`）：
   - `within_sphere([x, y, z], r)` / `within_sphere(center = [...], radius = r)` → `WithinSphere`。
     中心与半径按**长度**字面量解析（mm 默认，cm/m/in 换算）；中心有限、半径有限且 `> 0`。
   - `normal_parallel(+Z)` / `normal_parallel(-X)` / `normal_parallel(axis = +Z)` / `normal_parallel([0,0,1])`
     → `NormalParallel`（与既有 `normal ~ +Z` 同语义：单侧外法向、5°）。
   - `within_box([min_x, min_y, min_z], [max_x, max_y, max_z])` / `within_box(min = [...], max = [...])`
     → 契约 v3.3 新增的 `WithinBox`（Lead D-025）；6 个界是长度字面量，逐轴 `min <= max`、全部有限。
   - **严格轴解析**（Lead 审查 b）：`axis_max`/`axis_min`/`parallel`/`normal ~` 共用的 `parse_axis_vec`
     不再把未知轴名静默落成 `+Z`、不再接受零向量；未知/零/非有限轴 → 编译错误（此前 `axis_max(+Q)` 被
     静默当成 `+Z`，而手写零轴 `AxisExtreme` 在 OCCT 侧是 `Err` —— 跨后端不一致被 DSL 掩盖）。
2. **参数非法的显式拒绝**：`radius <= 0` / 非有限中心 / 非 x/y/z 或零轴 / `within_box` 倒置或缺失界 /
   `top_k <= 0` 或非整数 → 编译期错误；两个 selector 后端把 `WithinSphere` 的 `radius <= 0`、
   `WithinBox` 的倒置/非有限界、`AxisExtreme` 的零/非有限轴都当 `Err`（解析后端原先静默 +Z / 静默空集，
   OCCT 原先把负半径注释成「空球」）。
3. **A10 另一半**（两后端 `AxisExtreme` + parser 默认值；Lead D-026 追认）：
   - parser 对 `axis_max(+Z)` / `axis_min(+Z)` 不再写死 `top_k = 4`，默认写哨兵 `top_k = 0`；
   - 两个后端的 `apply_extreme` 把 `0` 解释为「**真极值集**：与最大投影分并列（1e-3 并列阈值）的全部元素」，
     并列内仍按面积/长度降序、dense id 升序；显式 `top_k >= 1` 保留旧 top-k 语义；显式 `top_k = 0`
     被 parser 拒绝（用户不可写出哨兵）；
   - 结果：`faces(axis_max(+Z))` 在 100×80×50 盒+⌀24 通孔上是 **1 个顶面**（旧行为 = 顶面+3 侧面，
     35,280 mm³ → 73,068 mm³）；`edges(convex && axis_max(+Z))` 在**无孔盒**上仍是 **4 条并列顶棱**；
   - **披露（审查 a，不静默）**：在**含孔件**上，顶面圆棱（WP-S3 后是 convex）与 4 条顶棱在 z = 50 并列，
     默认极值集因此是 **5 条边（4 顶棱 + 1 个顶孔圆棱）**，旧固定 top-4 是 4 条且不含圆棱。这是 D-026
     语义的必然结果，已由 `axis_max_on_a_bored_plate_selects_the_tied_bore_rim` 显式钉住；要旧行为的
     调用方须显式写 `top_k = 4`（测试同时验证）。
4. **契约 v3.3 附录**（`docs/evidence/T15.0b_contract.md` 文末只增不改）：D7.8 `WithinBox`（代表点包含、
   边界含、`min > max`/非有限 → `Err`、两后端一致、DSL 语法）；D7.9 `AxisExtreme.top_k = 0` 极值集哨兵
   （1e-3 并列容差、显式 top-k 旧语义、用户不可写出 0、盒+孔=1 面 / 盒=4 棱的冻结对照）。
5. **evaluator**：无需改动——`Expr::Selector` 早已被求值器原样透传给 `query_selector`/特征操作，
   缺的只是 parser 生成这些谓词；端到端接线由 `local_selector_is_available_in_dsl` 与
   `within_box_narrows_to_corner_faces`（模型真跑出体积）钉住。

## 2. 完成判据自检（逐条：判据 / 实测 / 命令 / 结论）

| # | 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `within_sphere_narrows_to_8_edges` 绿（盒+孔，球选择器选出 8 条边，与 OCCT 一致） | `test ... ok`：解析侧 15→8（6 条直线边闭式中点 + 2 条 2π·12 圆棱）；两后端同 8 条、直线中点一致、圆棱长度 1e-3 相对内一致（`occt_backend::within_sphere_narrows_to_8_edges_on_both_backends ... ok`） | `cargo test -j 1 -p aether-lang --test wp_k2_local_selectors`；`cargo test -j 1 -p aether-kernel --features occt --test wp_k2_selector` | 通过 |
| 2 | `local_selector_is_available_in_dsl` 绿 | `test ... ok`：`edges(convex && within_sphere(...))` 圆角（399,790.35 mm³，8 棱窗口）与 `faces(normal_parallel(+Z))` 抽壳（73,068 mm³ 闭式）端到端成功 | `cargo test -j 1 -p aether-lang --test wp_k2_local_selectors local_selector_is_available_in_dsl` | 通过 |
| 3 | `faces_axis_extreme_returns_extreme_faces_only` 绿（A10 另一半；盒+孔 1 顶面） | `test ... ok`：parser 默认 `top_k = 0`；盒+孔面查询 1 个 z=50 顶面（面积≈7549.47）；显式 `top_k=4` 仍 4；盒 `edges(axis_max)=` 4 条并列顶棱 | `... faces_axis_extreme_returns_extreme_faces_only` | 通过 |
| 4 | `within_box_narrows_to_corner_faces` 绿（Lead D-025：盒件 box 选角部 1 面/1 棱，与 OCCT 一致） | `test ... ok`：`faces(within_box([-1,-1,20],[1,81,30]))` 恰好 x=0 侧面（面积 4000、质心 (0,40,25)）；`edges(convex && within_box([-1,-1,-1],[1,1,51]))` 恰好 (-X,-Y) 角 1 条 50 mm 竖棱；倒置/缺失/角度单位 → 编译错。两后端跨检 `occt_backend_within_box::within_box_selection_matches_occt_backend ... ok`（同面/同棱/倒置盒两后端都 Err） | `... within_box_narrows_to_corner_faces`；kernel 默认 + `--features occt` | 通过 |
| 5 | 三条（+within_box 共四条）都有 proven-red（基线冻结前 tip `cb7dcac` / 基线 `92af7b5` 上红） | 基线：`within_sphere`/`local_selector`/`within_box` 解析红（`Unknown selector predicate`）或 `E0599 no variant named WithinBox`；A10 `top_k` 断言 4≠0；kernel `top_k=0`→空集、负半径→`Ok([])`；**审查 b 红**：`axis_max(+Q)` 静默解析成功、零轴 axis 返回 `[5]`（+Z 假答案）。详见 `proven_red.json` + `raw/red_*.log` | 见 §3 | 通过 |
| 6 | `cargo test -j 1 -p aether-lang -p aether-kernel` + occt 变体全绿；既有测试一个不少 | 6 个套件合计 **378 passed / 0 failed**（下表）；既有测试文件 0 改动、0 删除、0 放宽；`fmt`/`clippy -D warnings` 0 警告 | `docs/evidence/waves/WP-K2/raw/d2_*.log` | 通过 |

全量套件（解冻增补后、当前树；`raw/d2_*.log`）：

| 套件 | 命令 | passed | failed |
|---|---|---|---|
| aether-lang（默认） | `cargo test -j 1 -p aether-lang` | 34 | 0 |
| aether-kernel（默认） | `cargo test -j 1 -p aether-kernel` | 86 | 0 |
| aether-lang `--features occt` | `cargo test -j 1 -p aether-lang --features occt` | 34 | 0 |
| aether-kernel `--features occt` | `cargo test -j 1 -p aether-kernel --features occt` | 118 | 0 |
| aether-kernel-occt（改动的 selector） | `cargo test -j 1 -p aether-kernel-occt` | 90 | 0 |
| aether-contracts（改动的契约 crate） | `cargo test -j 1 -p aether-contracts` | 16 | 0 |
| app 回归（既有 DSL `axis_max` 用户） | `cargo test -j 1 -p aether-app --test capability_boundary_eval --test golden_cad_benchmarks --test wp_d1_mass_properties` | 1+11+4 | 0 |

（首版冻结前在同一基线树上 5 套件合计 318→348 passed / 0 failed；解冻增补的差异全部来自本 WP 新契约
与新测试（within_box + 披露），本 WP 早期三个判据测试在每一套数字里都存在。旧日志保留在 `raw/`。）

另：`cargo fmt --all -- --check` 通过；`cargo clippy --all-targets -- -D warnings` 在
`-p aether-contracts -p aether-lang -p aether-kernel -p aether-kernel-occt` 默认与 `--features occt`
两种构建下均为 0 警告（`raw/d2_clippy_*.log`）。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

- **red commits**：`92af7b5`（首轮基线：parser 无 within_sphere/normal_parallel、axis_max 写死 top_k=4、
  后端空集/无校验）；`cb7dcac`（首版冻结 tip = 解冻增补的 red 基线：契约无 `WithinBox`、`axis_max` 宽松轴、
  解析后端零轴静默 +Z）。完整记录：`docs/evidence/waves/WP-K2/proven_red.json`。
- `within_sphere_narrows_to_8_edges` / `local_selector_is_available_in_dsl`：`92af7b5` 红 ——
  `CompilerDiagnostic { message: "Unknown selector predicate 'within_sphere'" }`。
- `faces_axis_extreme_returns_extreme_faces_only`：`92af7b5` 红 —— `... frozen 4 (A10) — left: 4, right: 0`。
- `within_box_narrows_to_corner_faces`：`cb7dcac` 红 —— 两个测试 crate 编译失败
  `error[E0599]: no variant named WithinBox found for enum SemanticPredicateContract`（契约根因）；
  产品级：master 构建上同一 DSL 源返回 4xx `Unknown selector predicate 'within_box'`。
- 两后端 kernel 用例：`top_k = 0` 基线返回空集；`WithinSphere radius_mm = 0` / `WithinBox min>max` 基线
  静默 `Ok`；`AxisExtreme` 零轴基线解析侧静默 `+Z`（返回 `[5]`）而 OCCT `Err`（跨后端不一致）。
- **产品级 proven-red（Gate-S v2 仪器实跑，4 条 draft）**：无 WP-K2 的 master 构建上
  `refused / lie / lie / refused`，其中 A10 用例实测 `volume_after_mm3 = 35,279.99999999998`（应为
  73,068，register A10 的 LIE）；本 WP 构建上 `pass / pass / pass / pass`（within_box 用例实测
  84,168.00000000007 = 闭式 400,000 − 97·74·44）。
  证据：`gate_s_draft_case_run_baseline.json`（基线 `G:/newcad/target/debug/aether-app.exe`）与
  `gate_s_draft_case_run.json`；两份 JSON 现均带 `binary_sha256` / `tested_source_commit` /
  `binary_role` 三个 provenance 字段（审查 P6），draft runner 只读调用仪器 `driver.py`/`model.py`。

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

改动（产品 + 契约 + 测试 + 证据）：

| 文件 | 类型 | 内容 |
|---|---|---|
| `crates/aether-contracts/src/lib.rs` | 改（**仅新增**，D-025 授权） | `SemanticPredicateContract::WithinBox { min, max }` 变体（文档注释冻结代表点/边界/错误规则） |
| `docs/evidence/T15.0b_contract.md` | 改（**仅文末追加**） | Contract v3.3 附录：D7.8 `WithinBox`（13/13 谓词）、D7.9 `top_k = 0` 极值集哨兵 |
| `crates/aether-lang/src/parser.rs` | 改 | `within_sphere` / `normal_parallel` / `within_box` 语法与参数校验；`axis_max/axis_min` 默认 `top_k=0` + 显式 top_k；**严格轴解析**（未知/零/非有限轴 → Err） |
| `crates/aether-kernel/src/selector.rs` | 改 | `apply_extreme` 极值集；`WithinSphere`/`WithinBox` 参数校验；`AxisExtreme` 轴校验（零轴不再静默 +Z）；`WithinBox` 代表点包含（面质心/边中点/顶点） |
| `crates/aether-kernel-occt/src/selector.rs` | 改（语义对齐） | 同款极值集、`WithinBox` 代表点包含 + 界校验、`AxisExtreme` 轴前置校验；模块文档 |
| `crates/aether-lang/tests/wp_k2_local_selectors.rs` | 新增/改 | 5 个测试：4 条完成判据 + 参数校验（含 within_box 与严格轴） |
| `crates/aether-kernel/tests/wp_k2_selector.rs` | 新增/改 | 默认 6 个 + occt 变体 6 个（极值集/球/盒选择/负参数/含孔件 5 边披露/严格轴） |
| `docs/evidence/waves/WP-K2/{proven_red.json, REPORT.md, gate_s_case_draft.json, gate_s_draft_case_run*.json, raw/}` | 新增/改 | 四件套证据（4 条 Gate-S draft 用例） |
| `docs/evidence/gate_s/case_change_records/WP-K2.json` | 新增/改 | 4 条**新增** Gate-S 用例记录（additive only） |

- **既有测试**：0 个被修改、删除、跳过或放宽；`baseline_changes/ledger.jsonl` **无需新增条目**
  （没有既有期望值变更；`edges(convex && axis_max(+Z))` 在无孔盒上仍为 4 边，既有 app 回归 16/16 通过）。
- **契约**：按 D-025 只增不改——新增 `WithinBox` 变体 + 文末 v3.3 附录；D1–D17 与 v3/v3.1/v3.2 正文未改。
  `top_k = 0` 哨兵按 D-026 追认并写入 D7.9；显式 `top_k = 0` 被 parser 拒绝（用户不可写出）。
- Gate-S：`tools/gate_s/**` 未修改；4 条 draft 用例经仪器自身 `load_cases`/`judge`（只读调用）实跑
  pass/pass/pass/pass，master 构建 refused/lie/lie/refused。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **披露语义（审查 a，已做但不静默）**：`edges(convex && axis_max(+Z))` 在**含孔件**上默认从 4 边变 5 边
   （4 顶棱 + 1 顶孔圆棱）。这是 D-026 极值集的必然结果，已由
   `axis_max_on_a_bored_plate_selects_the_tied_bore_rim`（两后端）显式断言并在本报告 §1.3/§2 披露；
   既有工程若依赖"恰好 4 边"必须显式写 `top_k = 4`。若 Lead 希望改为"默认排除 smooth/曲面边"，那是
   `AxisExtreme` 的契约语义变更，需另立条款（不在本 WP）。
2. **严格轴解析的行为面**：未知/零/非有限轴现在是编译错误（此前静默 `+Z`）。合法模型的语义完全不变；
   但 `docs/` 语料里若有故意用 `+Q` 之类的写法会由"静默成功"变"编译错"——全量套件与 app 回归均绿，
   未见此类用例。若发现，属必须修复的坏输入，不是回归。
3. **局部选择参数只支持字面量**：`within_sphere`/`within_box` 的 bounds 在 parse 期生成谓词，不能引用
   `param` 或表达式（AST 的 `Expr::Selector` 承载已实例化的契约谓词）。参数驱动局部选择需 AST/契约层改造，
   属后续 WP。
4. **Gate-S 仅覆盖 default 构建**：OCCT 的 shell 开面体积不是解析闭式（带孔/侧面解析抽壳边界属 WP-K10），
   因此 draft 不做 both-build；OCCT 侧由两后端一致性单测覆盖。
5. **磁盘事故记录（供 Lead 参考）**：本机 `G:` 曾 100% 满导致编译/链接失败（`os error 112` / `LNK1108`），
   已清理本 WP `incremental` 并以 `CARGO_INCREMENTAL=0` 复跑，判据全绿；产品代码未变。
6. **register 口径（审查 P8）**：`fixed = 4/4` 是**本 WP 动作**口径（within_sphere / normal_parallel /
   within_box / A10 默认），不是 register 条目口径。register 侧：**A10** 由 WP-K1（并列 tie-break 后半）
   + 本 WP（`top_k=0` 极值集默认）两半合起来才算修好；**R05** 只处理了 DSL 暴露与 `WithinSphere`/`WithinBox`
   路径，`NormalParallel` 在**曲面上**（解析侧返回布尔 vs OCCT 直接 `Err`）仍是 R05 未覆盖的半，属契约 v4
   范畴；`Vertices` 域两后端同样不一致（D7.6：OCCT 无 `TopoDS_Vertex` → 整域 `Err`），本 WP 未新开用例。
   Lead 验收时请按 register 口径另算，勿把本报告的 `4/4` 当 register fixed。
7. **跨后端已知差异（审查 P7，非本 WP 引入）**：`faces(normal_parallel(+Z))` 在含曲面（如圆柱孔壁）实体上
   解析侧照常返回布尔、OCCT 对曲面面直接 `Err`（D7.4）；`vertices(...)` 域 OCCT 恒 unsupported（D7.6）。
   这两个差异在 WP-K1 的 R05 报告里已登记为未覆盖半，本 WP 的 DSL 化没有改变它们的行为，也未新增
   "带曲面件的 `normal_parallel`" 测试；若需要闭环，应随 R05 契约 v4 一并处理。
