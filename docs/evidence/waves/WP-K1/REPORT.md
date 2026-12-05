# WP-K1 报告 — 选择器语义（A10/R05 的一半）：`EdgeParallel` D7.7 v3 + 两后端同结果

- **base commit**：`29ec7995851a51fb00a0e301911a13634c4246bc`（`task/WP-K1` 从 master 拉出）
- **分支**：`task/WP-K1`（未提交 master；采集期间母仓 master 已前进到 `dca095a`，与本 WP 触动的文件零重叠，可干净合并）
- **范围**：`crates/aether-kernel/src/selector.rs`、`crates/aether-kernel-occt/src/selector.rs`、本 WP 新增测试、相关注释、`docs/evidence/waves/WP-K1/**`、`docs/evidence/gate_s/case_change_records/WP-K1.json`
- **契约**：未改动（`docs/evidence/T15.0b_contract.md` / `crates/aether-contracts/**` 0 改动）

## 1. 做了什么（逐条对应任务动作编号）

| # | 动作 | 落地 |
|---|---|---|
| 1 | 按契约 D7.7 v3 修正 `EdgeParallel`（非直线 → `Ok(false)`；零长度 → `Err`），`NormalParallel` 同规则 | 两后端都改成"先分类、后判角"：`Straight` → 按双向角度容差；`NonStraight`（闭环圆边/圆弧/样条/缝边）→ `Ok(false)`；`Degenerate`（零长度/零切向，如球极点、圆锥顶点）→ `Err`。判定表由 `aether_contracts::evaluate_edge_parallel` 冻结，两后端只负责"边/面 → 类别"。`NormalParallel` 的退化行同样收紧：解析后端不再 `unwrap_or(+Z)` 静默替换，零/非有限法向或零 `dir` → `Err`（OCCT 侧本来已如此）。 |
| 2 | 与解析后端行为对齐（同一查询两后端同结果） | ① `EdgeParallel`：同一 `box 100×80×50 + ⌀24 通孔`（15 条边，含 2 条闭环圆边 + 1 条孔缝直线）上，`+Z/+X/+Y/(1,1,1)` 四个查询两后端选中 **同一组边**（数量 5/4/4/0，边中点逐个 ≤1e-6 mm 相等）。② `AxisExtreme`：OCCT 的 tie-break 从"升序 dense id"改成与解析后端完全一致——分数差 ≤1e-3 视为并列 → 按 **面积/长度降序**，再按 dense id 兜底；`faces(axis_max(+Z)) top_k=1..6` 与 `edges(axis_max(+Z)) top_k=1..3` 两后端一致（A10 的后端分叉半）。 |
| 3 | 既有 occt-gated 测试与新契约冲突 → 授权翻转 1 条 | `crates/aether-kernel-occt/tests/selector.rs::edge_parallel_on_a_circular_edge_is_an_error_not_false` 期望值由 `Err` 翻转为 `Ok`（选中 1 条 seam；`+X` 为空选择且不报错），测试名保留以维持 W0/W1 测试清单可追溯。理由 + 原/新断言见 `docs/evidence/gate_s/case_change_records/WP-K1.json`，proven-red 见 §3。 |
| 4 | 同步 6 处旧 D7.7 文案 | `crates/aether-kernel-occt/src/selector.rs`：① 模块映射表 `EdgeParallel` 行；② 设计规则 1（"Undecidable is Err, never false"）；③ `AxisExtreme` 差异段（tie-break 已对齐，不再"documented difference"）；④ "Is this edge a straight line?" 容差段；⑤ `straight_edge_direction` 文档；⑥ 4 条把曲线边当错误的旧 error 文案（连同函数一起重写为 `classify_edge_straightness`）。另：`crates/aether-kernel/src/selector.rs` 新增 D7.7 v3 模块文档；`crates/aether-kernel/tests/auto_kernel.rs` 中"圆柱孔会让 EdgeParallel 失败（contract D7.7）"的过时注释改为 v3 表述（仅注释，断言未动）。 |
| 5 | 正常直线边选择器零回归 | 两后端 `box` 上的 `+X/+Y/+Z/对角线` 查询结果不变（4/4/4/0，两后端几何一致）；`cargo test -p aether-kernel`（57 passed）与 `-p aether-kernel-occt --features occt`（66 passed）全绿；既有测试名集合与 W1 基线比对 **missing=0**（见 §2 表 5）。 |

## 2. 完成判据自检（判据 / 实测值 / 命令 / 结论）

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `edge_parallel_matches_analytic_backend` 绿（两后端同结果） | `1 passed; 0 failed`；完整文件 `4 passed; 0 failed` | `cargo test -j 1 -p aether-kernel --features occt --test wp_k1_selector`（`CARGO_TARGET_DIR=G:/newcad/target/occt-feat-wp-k1`） | **通过** |
| 2 | `degenerate_edge_still_errs` 绿 | 解析侧 `1 passed`；OCCT 侧 `1 passed`（球极点/圆锥顶点零长度边 → `Err` 含 "zero length" 且不含 "curved"） | `cargo test -j 1 -p aether-kernel --test wp_k1_selector degenerate_edge_still_errs`；`cargo test -j 1 -p aether-kernel-occt --test wp_k1_selector` | **通过** |
| 3 | 两条都有 proven-red（在修复前代码上确实红） | red commit `29ec7995851a51fb00a0e301911a13634c4246bc`；kernel 侧 `0 passed / 4 failed`、occt 侧 `0 passed / 2 failed`、翻转用例 `0 passed / 1 failed`，exit code 101 | 见 §3 与 `docs/evidence/waves/WP-K1/proven_red.json` | **通过** |
| 4 | `cargo test -j 1 -p aether-kernel` 全绿 | `13 binaries / 57 passed / 0 failed / 0 ignored` | `cargo test -j 1 -p aether-kernel`（`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K1`） | **通过** |
| 5 | `cargo test -j 1 -p aether-kernel-occt --features occt` 全绿 | `11 binaries / 66 passed / 0 failed / 0 ignored` | `cargo test -j 1 -p aether-kernel-occt --features occt`（`CARGO_TARGET_DIR=G:/newcad/target/occt-feat-wp-k1`、`OCCT_ROOT=...`） | **通过** |
| 6 | 既有测试一个不少（除授权翻转 1 条） | 与 W1 基线名集合比对：kernel 默认 `baseline=54 current=57 missing=0`；occt `63/66 missing=0`；kernel(occt feature) `69/75 missing=0`。新增名全部可解释为 WP-S3 的 1 条 + 本 WP 的 2~4 条 | `python docs/evidence/waves/WP-K1/compare_test_names.py ...`（输出 `docs/evidence/waves/WP-K1/test_name_diff.txt`） | **通过** |
| 7 | 静态检查（仓内门禁标准，非本 WP 判据） | `cargo fmt --all -- --check` exit 0（`fmt_check.log`）；`cargo clippy -p aether-kernel --all-targets --features occt -- -D warnings` exit 0（`clippy_kernel.log`）；`cargo clippy -p aether-kernel-occt --all-targets -- -D warnings` exit 0（`clippy_occt.log`） | 见同名日志 | **通过** |

**验证日志索引**（均在 `docs/evidence/waves/WP-K1/raw/`）：`final_wp_k1_kernel_occt.log`（判据 1）、`final_wp_k1_named_edge_parallel.log`、`final_wp_k1_named_degenerate_default.log` / `final_wp_k1_named_degenerate_occt.log`（判据 2）、`final_full_default.log`（判据 4）、`final_full_occt.log`（判据 5）、`final_full_kernel_occt.log`（跨后端全量 75 passed）、`test_name_diff.txt`（判据 6）、`fmt_check.log` / `clippy_*.log`（判据 7）。

**相邻 crate 回归复核（非本 WP 必过项，供 Lead 判断影响面）**：`final_lang_default` 11 passed、`final_lang_occt` 11 passed、`final_app_default` 51 passed、`final_app_occt` 62 passed，全部 `0 failed`。选择器行为变化（§4 行为变化 1/2）没有在 DSL/app 层制造回归。

复跑脚本：`run_verification.sh`；测试名比对：`compare_test_names.py`；日志汇总：`summarize_tests.py`。

**报数（按 V3 §1 口径）**：`fixed = 2`（R05 的 `EdgeParallel` 半：两后端对曲线边同答 `Ok(false)`；A10 的后端分叉半：`AxisExtreme` top-k 两后端同集合），`resolved = 3`（另含动作 1 的 `NormalParallel` 退化行接线），`not_covered = 2`（A10 的 **`top_k` 语义半**：`faces(axis_max(+Z))` 仍会选 4 个面、仍会开出 35,280 的怪形，属 parser/evaluator 的域相关默认值，不在本 WP write scope；R05 的 **`NormalParallel` 曲面法向半**：D7.7 v3 明文不改，OCCT 仍 `Err`、解析后端仍 `Ok`）。**本 WP 不宣称 A10/R05 已整体修好。**

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

red commit：`29ec7995851a51fb00a0e301911a13634c4246bc`（product sources 未改，仅 WP-K1 测试存在）。采集时间 2026-12-06 01:36 +0800。原始日志见 `docs/evidence/waves/WP-K1/raw/proven_red_*.log`，结构化记录见 `proven_red.json`。

| 编号 | 用例 | 修复前（exit 101）输出摘要 |
|---|---|---|
| (a) | `occt_backend::edge_parallel_matches_analytic_backend` | `OCCT EdgeParallel on the bored plate must decide curved edges as Ok(false), not Err (contract D7.7/v3, register R05), got: EdgeParallel: edge … is closed or degenerate (its endpoints coincide) — a full circular edge is curved and has no single direction (contract D7.7)` |
| (a2) | 翻转用例 `edge_parallel_on_a_circular_edge_is_an_error_not_false` | `a circular edge is NonStraight, i.e. Ok(false) — contract D7.7/v3 must not Err: "EdgeParallel: edge … closed or degenerate …"` |
| (b) | `degenerate_edge_still_errs`（解析侧） | `contract D7.7/v3: a zero-length edge has no direction and is invalid geometry, so EdgeParallel must Err: [1]`（零长度边被静默算成 `Ok(false)`） |
| (b) | `degenerate_edge_still_errs`（OCCT 侧） | `the Err must be the degenerate-edge error (zero length), got: EdgeParallel: edge … closed or degenerate (its endpoints coincide) — a full circular edge is curved …`（零长度边被混同圆弧边） |
| (c) | `occt_backend::axis_extreme_top_k_matches_analytic_backend` | `faces(axis_max(+Z)) top_k=2: the OCCT backend must select the same faces as the analytic backend (A10) — it must break equal projection scores by face area, not by dense id: selected face #0 has area 4000 on one backend, 5000 on the other` |
| (d) | `normal_parallel_degenerate_normal_errs` | `a zero face normal cannot decide NormalParallel; the analytic backend must Err: [1]`（`unwrap_or(+Z)` 静默替换） |

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

| 文件 | 类型 | 说明 |
|---|---|---|
| `crates/aether-kernel/src/selector.rs` | 产品 | `EdgeParallel` → `classify_edge` + 契约判定表；`NormalParallel` 退化法向/dir → `Err` 不再回退 `+Z`；新增模块文档与常量。其余谓词逻辑 0 改动（含 `AxisExtreme` 的解析侧 tie-break，原样作为对齐基准）。 |
| `crates/aether-kernel-occt/src/selector.rs` | 产品 | `straight_edge_direction`（曲线边一律 `Err`）→ `classify_edge_straightness` + 契约判定表；`Element` 增加 `size`，`apply_extreme` tie-break 改为"分数 → 面积/长度降序 → dense id"；同步 6 处旧 D7.7 文案与 `AxisExtreme` 差异说明。 |
| `crates/aether-kernel/tests/wp_k1_selector.rs` | 新增测试（4 条） | 默认套件 2 条（`degenerate_edge_still_errs`、`normal_parallel_degenerate_normal_errs`），`--features occt` 另 2 条（两后端同结果 ×2）。 |
| `crates/aether-kernel-occt/tests/wp_k1_selector.rs` | 新增测试（2 条） | `closed_circular_edges_are_false_not_error`、`degenerate_edge_still_errs`（球/圆锥退化边）。 |
| `crates/aether-kernel-occt/tests/selector.rs` | 既有测试 **1 条授权翻转** | `edge_parallel_on_a_circular_edge_is_an_error_not_false`：`Err` 断言 → `Ok(1 seam)` + `+X` 空选择。依据 = 契约 v3 D7.7 + FEASIBILITY_AUDIT §B5(a)；记录 `docs/evidence/gate_s/case_change_records/WP-K1.json`。断言未放宽（仍钉住"闭合圆边"情形，且新增"NonStraight 被排除且不中止查询"）。 |
| `crates/aether-kernel/tests/auto_kernel.rs` | 既有测试**仅注释** | 过时的 "圆柱孔会让 EdgeParallel 失败（contract D7.7）" 理由注释改为 v3 表述；无语义/断言改动。 |
| `docs/evidence/waves/WP-K1/**` | 证据 | `proven_red.json` + red/green/full 日志 + 测试名比对脚本与结果 + 本报告。 |
| `docs/evidence/gate_s/case_change_records/WP-K1.json` | 新增记录 | 授权翻转的原/新断言与依据。 |
| 契约（`T15.0b_contract.md`、`crates/aether-contracts/**`） | **0 改动** | 遵循红线 2。 |

**行为变化（有意，需 Lead 知悉）**

1. OCCT `EdgeParallel` 在含曲线边的实体上不再整查询 `Err`：带孔的件上 `edges(parallel(+Z))` 从"报错/回退"变成"选中 5 条（4 竖边 + 孔缝直线）"。这是 R05 的修复本体。
2. 解析后端 `EdgeParallel` 对曲线边不再是"中点切向直接比"：此前 `parallel(+Y)` 在带孔板上会把 2 条孔口圆边也算进来（圆边中点的切向正好 ±Y），现在按 v3 排为 `NonStraight → Ok(false)`，只选 4 条直边。**这是 v3 语义修正，不是回归**（该行为此前两后端本来就不一致）。
3. OCCT `AxisExtreme` 的 top-k 并列顺序变为"面积/长度降序"：对完全对称的重复元素（同分数 + 同面积/长度）仍以 dense id 兜底，可能取到对称等价中另一件（几何可互换）。
4. 解析后端 `NormalParallel` 在零/非有限法向或零 `dir` 时由 `Ok(true/false)` 变为 `Err`。

**未触碰**：`tools/gate_s/**`（红线 3，故本 WP 未新增 Gate-S 用例）、`apps/**`、`crates/aether-lang/**`（A10 的 `top_k` 语义不在本 WP scope）。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **A10 只修了"两后端同结果"的一半**：`parser.rs:712-726` 的 `axis_max/axis_min` 对 Faces 也固定 `top_k = 4`，`faces(axis_max(+Z))` 仍会选"顶面 + 3 侧面"（抽壳体积仍 35,280 而非 73,068）。要修需按域给默认 `top_k`（Faces=1 / Edges=4）或在 DSL 暴露 `top_k`，属 `aether-lang` 写范围（WP-K2 或新 WP）。**需要 Lead 决策归属。**
2. **R05 的 `NormalParallel` 曲面法向半未动**：D7.7 v3 明文"`NormalParallel` 一半不变（曲面仍 `Err`）"，OCCT 保持 `Err`、解析后端仍返回布尔——两后端在"面集合里混有曲面"时仍分叉。把解析侧也改成 `Err` 会让既有测试 `analytic_shell_of_hollow_tube_has_constant_wall`（默认套件，禁止改）失败。若要与 OCCT 对齐，需契约 v4 + 该测试的授权变更。**需要 Lead 决策是否开契约 v4。**
3. **契约侧注释已过时（不在本 WP 写范围）**：`crates/aether-contracts/src/contract_v3.rs:17-20` 的 scope note 仍写 "`EdgeParallel` in `aether-kernel-occt` still returns `Err`"，`docs/evidence/T15.0b_contract.md:312` "实现现状" 段同样过时。按红线未改动，建议 WP0.1 负责人/Lead 打一行勘误（不改语义）。
4. **Gate-S 未复测**：`tools/gate_s/**` 属红线外，本 WP 未新增/修改用例。R05/A10 相关 Gate-S 用例的期望很可能会从 lie/refused 翻转为 pass，建议 WP-X1 前先对受影响用例重基线（否则 `lie_count` 会虚高或出现"预期旧的错行为"的反向断言）。**需要 Lead 安排。**
5. **风险（低）：OCCT 的 `AxisExtreme` 边长度 tie-break 用 tessellation 折线长**，解析后端用精确 `length_mm`；对"分数并列的曲线边"两者在 1e-4 量级上可能排序不同（本 WP 的标定夹具里参与 top-k 的都是直边，未触发）。已在模块文档注明。
6. **验证边界**：本 WP 的必过命令只覆盖 `aether-kernel` / `aether-kernel-occt` 两个 crate；`aether-app`/`aether-lang` 的选择器相关用例（DSL `parallel`/`axis_max` 路径）未在本次必过项内，建议 Lead 的全局门禁复核（选择器行为变化 1~2 已在 §4 列明，预期只影响"带孔件 + parallel"的路径）。
