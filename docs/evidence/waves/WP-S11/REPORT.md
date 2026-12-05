# WP-S11 报告

- WP: **WP-S11 多连通体写出（S11/M02）**
- 分支: `task/WP-S11`（基线 `master` = `e3061298cb5f33c2e75a0cbbcf9a4209390d42ef`）
- 代理: `wp-s11`，日期 2026-12-06
- 写范围: `crates/aether-kernel/src/{brep,step_io}.rs`（+ 新测试 + `docs/evidence/waves/WP-S11/**` + `docs/evidence/gate_s/case_change_records/WP-S11.json`）；未改 `tools/gate_s/**`、未碰契约、未改既有测试/断言/容差。

## 1. 做了什么（逐条对应 PLAN_V3 §4.2 WP-S11 动作）

1. **数据模型加 shell 分区（多连通体 → 每连通分量一个 shell/solid）** —
   `crates/aether-kernel/src/brep.rs` 新增
   - `ShellPartition { face_ids }`：一个连通体的面集合；
   - `partition_exact_brep_shells(&ExactManifoldSolidBRep)`：**并查集**（union-find）按「共享边 **或** 共享顶点」把面合并成连通分量；结果确定（分量按最小 face id 排序、分量内 face id 升序），不依赖 HashMap 迭代序；
   - `partition_faceted_brep_bodies(&BRepSolid)`：faceted 网格同理（按共享顶点索引），写 FACETED 路径也遵守「一条 CLOSED_SHELL 必须连通」。
   - 分区是**从已有拓扑派生**（不是另存一份 `outer_shell` 之外的字段），所以模型的两份表示不可能互相漂移；单连通体恰好 1 个分区，单件路径逐字节不变。
2. **STEP 写出改为每体一个 `MANIFOLD_SOLID_BREP`** — `crates/aether-kernel/src/step_io.rs`：
   - 精确路径 `write_exact_shape_into_context`：`CLOSED_SHELL` + `MANIFOLD_SOLID_BREP` 由「一个装所有面」改为**每个连通体各一个**（`CLOSED_SHELL('',(...))` 只含本体的面）；所有 body 的 `#id` 与 world axis 一起放进同一个 `ADVANCED_BREP_SHAPE_REPRESENTATION`（AP214/AP242 允许一个 shape rep 携带多个 solid item）。第一个体沿用 part 名（单件字节不变），后续体用稳定后缀 `<name>#<k>`；
   - faceted 路径 `write_faceted_brep_into_context` 同样改为每连通体一个 `CLOSED_SHELL`+`FACETED_BREP`；
   - 颜色/`RGB` 样式按 body 逐个写出。
3. **`compile_assembly_to_stp_string` 复用评估**：装配路径本身就是「每件一个 product」，本次复用其底层 `write_exact_shape_into_context`，因此装配路径**自动获得**多体支持；没有为单件路径引入 assembly 包装（那会改变 FILE_NAME/PRODUCT 语义，属 WP-S12/WP-D2 范围）。
4. **不许「只导最后一个」/「合并成一个但几何缺失」**：见 §2 的逐体体积断言——测试把 STEP 文件里的每个 `MANIFOLD_SOLID_BREP` 单独遮罩解析回来重建 B-Rep 并测量体积（1000 mm³ + 8000 mm³），不是只数实体个数。
5. **Gate-S 用例草案 + case_change_record**（不改 `tools/gate_s/**`）：
   - `docs/evidence/waves/WP-S11/gate_s_case_draft.json`（2 条：S 类「disjoint union 两体两壳 + MANIFOLD 表示」、R 类「单体仍恰好一壳」）；
   - `docs/evidence/gate_s/case_change_records/WP-S11.json`（additive：冻结断言 `shell_count_equals_solids` 已能见证本修复，无需新断言类型；记录冻结用例 `C-AUDIT-S11-disjoint-shells` 的 LIE→PASS 属产品变化，以及 2 条 independent-`let` 残余 LIE 的归属）。

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

环境（照抄）：

```bash
cd /g/newcad/.worktrees/WP-S11
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S11
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
cargo test -j 1 -p aether-kernel --test wp_s11_multi_body_shells
```

| 判据 | 命令 | 实测值 | 结论 |
|---|---|---|---|
| `disjoint_union_of_2_has_2_shells` 绿：两不相交盒并集 → STEP 里 **2 个 MANIFOLD_SOLID_BREP**，各自体积正确 | `cargo test -j 1 -p aether-kernel --test wp_s11_multi_body_shells` | `test disjoint_union_of_2_has_2_shells ... ok`；STEP 解析回 2 个 body，体积 **1000 mm³**（10 mm 盒）与 **8000 mm³**（20 mm 盒），总 9000 mm³；`CLOSED_SHELL` = 2 | **通过** |
| `shell_count_equals_solid_count` 绿 | 同上 | `test shell_count_equals_solid_count ... ok`；s10b 同款 2×40 mm 立方体（128000 mm³）：模型连通体数 2 == `CLOSED_SHELL` 2 == `MANIFOLD_SOLID_BREP` 2；单体对照 1==1 | **通过** |
| 两条都有 proven-red（基线 master 红） | `git checkout 2a91670`（仅测试提交；产品码=master `e306129`）后同命令 | `test result: FAILED. 0 passed; 2 failed`，`left: 1, right: 2`（1 个 `MANIFOLD_SOLID_BREP`、1 个 `CLOSED_SHELL` 承载 2 个断开壳） | **通过**（见 §3 与 `proven_red_disjoint_union.log`） |
| `cargo test -j 1 -p aether-kernel` 全绿 | `cargo test -j 1 -p aether-kernel --no-fail-fast` | 22 个测试 target **82 passed / 0 failed**（exit 0），含 2 条新测试（`kernel_suite_after_fix.log`） | **通过** |
| 既有测试一个不少 | `git grep -c '#\[test\]' master -- 'crates/aether-kernel/**'` vs 分支 | master **106** 条 → 分支 **108** 条（= 106 + 本条 2 条新增）；`git diff --stat` 无既有测试文件改动 | **通过** |
| 官方门（本 WP 自查） | `cargo fmt --all -- --check` / `cargo clippy -j 1 -p aether-kernel --all-targets -- -D warnings` | 均 exit 0 | **通过** |
| 端到端 DSL（`let` 并集经产品 STEP 通道） | `cargo test -j 1 -p aether-lang --test wp_s11_multi_body_export` | `test two_disjoint_lets_united_export_two_shells_end_to_end ... ok`：`s10b_union_disjoint` 模型 evaluate → `write_step` 得到 2 `MANIFOLD_SOLID_BREP` / 2 `CLOSED_SHELL`，union 体积 128000 mm³ | **通过** |

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

- 基线产品码：`master` `e3061298cb5f33c2e75a0cbbcf9a4209390d42ef`
- 仅测试提交（红态可复现点）：`2a916705ffdebcd4fca4e07c18d58fdb0c4f9b9f`（`test(wp-s11): failing multi-body STEP shell tests`）
- 命令：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S11 cargo test -j 1 -p aether-kernel --test wp_s11_multi_body_shells`
- exit code：**101**；`test result: FAILED. 0 passed; 2 failed`
  - `disjoint_union_of_2_has_2_shells`：
    `assertion left == right failed: S11: the union of two disjoint solids must write TWO MANIFOLD_SOLID_BREP (one per body), not one header that silently claims both. left: 1, right: 2`
  - `shell_count_equals_solid_count`：
    `assertion left == right failed: the file must contain one CLOSED_SHELL per body of the model (1 shells for 2 bodies). left: 1, right: 2`
- 原始日志：`docs/evidence/waves/WP-S11/proven_red_disjoint_union.log`；结构化记录：`proven_red.json`。
- 修复后绿：`docs/evidence/waves/WP-S11/green_after_fix.log`、`green_lang_after_fix.log`。

## 4. 影响面

| 文件 | 改动 | 说明 |
|---|---|---|
| `crates/aether-kernel/src/brep.rs` | +129 行 | `ShellPartition` + 并查集分区（exact / faceted）；纯新增，无既有函数语义变化 |
| `crates/aether-kernel/src/step_io.rs` | +80 / −18 行 | 精确与 faceted 写出改为「每连通体一 shell/solid」；单连通体输出逐字节不变 |
| `crates/aether-kernel/tests/wp_s11_multi_body_shells.rs` | 新文件（2 测试） | 独立 oracle：测试内自带并查集算连通体数 + 从 STEP 字节遮罩解析逐体体积 |
| `crates/aether-lang/tests/wp_s11_multi_body_export.rs` | 新文件（1 测试） | 端到端：DSL `let`/`boolean_union` → evaluator → `write_step` |
| `docs/evidence/waves/WP-S11/**` | 新增 | `proven_red.json`、3 份日志、`gate_s_case_draft.json`、本报告 |
| `docs/evidence/gate_s/case_change_records/WP-S11.json` | 新增 | additive case_change_record（不改 `tools/gate_s/**`） |

- 既有测试改动：**0**（无删除、无 skip/ignore、无期望值/容差变更）。
- 契约（`aether-contracts`、`T15.0b_contract.md`）：**未触碰**。
- `tools/gate_s/**`：**未触碰**；冻结用例 `C-AUDIT-S11-disjoint-shells` 的 LIE→PASS 是产品变化，需 Lead 合并后跑 gate 复核。
- 既有 STEP 行为：单连通体（含装配的每个 instance）走原实体顺序与字节；`FACETED_BREP`/`MANIFOLD_SOLID_BREP` 单件路径不变（既有 kernel 全绿为证）。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

- **fixed / resolved / not_covered 三个数**：
  - `fixed = 1`（S11「多连通体写出」这一缺陷：shell 分区 + STEP 每体一 solid；由 2 条新断言 + 1 条端到端测试见证）；
  - `resolved = 1`（冻结探针 `C-AUDIT-S11-disjoint-shells` 预期 LIE→PASS；需 Lead 合并后跑 Gate-S 复核）；
  - `not_covered = 2 条冻结 S11 探针 + M02`（见下）。
- **not_covered-1：`C-AUDIT-S11-two-let` / `C-SILENT-unused_solid_dropped` 仍为 LIE（残余 S11）**。现象：两个**互不相连、也没有布尔合并**的 `let`（`let keep = box(10mm); let drop = box(20mm);`）只有最后一个进入 `final_handle`，快照体积 8000 而非 9000。这需要「多体实体句柄」+ 求值器对未被消费的 `let` 根做聚合的语义，涉及 kernel/contracts/evaluator 接口，超出本 WP 的写范围与「不碰契约」红线。建议单开后续 WP（记入 case_change_record 与 proven_red.json 的 not_covered）。
- **not_covered-2：M02（BOM 产品出口）**。PLAN_V3 §4.4 把 BOM 出口（件号/数量/材料/质量）划给 WP-D2；本 WP 只做了 S11 的「多体 STEP 写出」半边，未实现 BOM。
- **风险 1**：本 WP 未运行冻结的 Gate-S 仪器（需要构建 `aether-app` 产品二进制，且门禁由 Lead 跑）；`C-AUDIT-S11-disjoint-shells` 的 LIE→PASS 目前以内核/端到端测试为证据，合并后请用 `python tools/gate_s/run.py --fast` 复核。
- **风险 2**：多体 faceted 路径（每连通体一个 `FACETED_BREP`）已实现并保持单件字节不变，但没有为「faceted 多体」单独加断言（Gate-S 的 S11 用例走的是精确路径）。如需覆盖可在后续 case_change 追加。
- 无契约冲突；无需 Lead 决策的阻塞项。
