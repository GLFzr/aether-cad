# WP-S11 独立审查（补审查）

> 审查代理：rev-bf2（无实现记忆；仅依据仓库、原始证据、复跑与独立产品探针）。2026-12-07。
> 纪律：只新增本文件；未修改任何产品代码、测试或其它证据；未执行 `git checkout/reset/stash/rebase`。

## 审查对象与基线

| 项 | 值 |
|---|---|
| WP | WP-S11「多连通体写出」（S11 / M02 的一半） |
| 测试 commit | `2a91670`（test(wp-s11): failing multi-body STEP shell tests；产品码 = master `e306129`） |
| 实现 commit | `62f0710`（feat(step): one MANIFOLD_SOLID_BREP per connected body；父 `2a91670`） |
| 证据 commit | `c5d1c8d`（pin fix commit）、`aba17f7`（red/green 日志） |
| 合并 commit | `2b6ecbe`（第一父 master `084826a`，第二父 `aba17f7`） |
| 基线 | master `e306129`（`proven_red.json` 的 repo_head） |
| 声明 scope（PLAN_V3 §4.2） | `crates/aether-kernel/src/{brep,step_io}.rs` |
| 实际改动 | 产品：`brep.rs`(+129)、`step_io.rs`(+80/−18)；新增测试：`crates/aether-kernel/tests/wp_s11_multi_body_shells.rs`（2 tests）、`crates/aether-lang/tests/wp_s11_multi_body_export.rs`（1 test）；证据 + `docs/evidence/gate_s/case_change_records/WP-S11.json` |
| 契约 / `tools/gate_s/**` | 0 改动（`git diff --stat e306129 aba17f7 -- crates/aether-contracts tools/gate_s` 为空） |
| 本审查复跑基线 | master `875d667`（`git diff f1c584b 875d667 -- crates/aether-kernel` 为空；`875d667` 仅给 `aether-kernel-occt/tests/*` 加 feature gate） |

实现要点核对：`ShellPartition` + 并查集（`brep.rs:2621-2748`）；精确 writer 每连通体一个 `CLOSED_SHELL` + `MANIFOLD_SOLID_BREP`（`step_io.rs:954-1013`），faceted writer 每连通体一个 `FACETED_BREP`（`:793-811`）；单连通体恰好 1 个分区（`brep.rs:2694-2729`），首体沿用 part 名、后续 `<name>#<k>`（`step_io.rs:1004-1011`）。

## 逐条核对表

| # | 声明 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | `disjoint_union_of_2_has_2_shells`：两个不相交体 → 2 个 `MANIFOLD_SOLID_BREP`，逐体体积正确 | `crates/aether-kernel/tests/wp_s11_multi_body_shells.rs:129-185`；`docs/evidence/waves/WP-S11/green_after_fix.log`；复跑 | **PASS**：两个不同尺寸盒（10 mm/20 mm，防止"复制一体"蒙混）→ 测试内**独立并查集** oracle 得 2 体（`:47-89`）；导出非 degraded；STEP 文本 2 个 `MANIFOLD_SOLID_BREP(` + 2 个 `CLOSED_SHELL(`；逐体遮罩重解析（`:100-117`）得 1000 / 8000 mm³（rel ≤ 1e-9）。 |
| 2 | `shell_count_equals_solid_count`：shell 数 == 模型体数；单体不回归 | 测试 `:190-227` | **PASS**：2×40 mm 立方体（128,000 mm³）模型体数 2 == shells 2 == solids 2；单体盒对照 1 shell / 1 solid（防空转）。 |
| 3 | proven-red 真实 | `docs/evidence/waves/WP-S11/proven_red_disjoint_union.log`；`proven_red.json` | **PASS**：在 `2a91670`（仅测试提交，产品码 = `e306129`）同命令 exit 101，两条均 `left: 1, right: 2`（1 个 solid / 1 个 shell 承载 2 个断开壳）；`62f0710` 对测试文件只做 rustfmt（断言未变，见 `git show 62f0710 -- tests/wp_s11_multi_body_shells.rs`），红态可复现。 |
| 4 | STEP 能被重新解析（逐体几何，不是只数实体） | 测试 `:100-117`；独立产品探针 `target/tmp/rev_probe3_step_import.out`、`rev_probe_s8_s11.out` | **PASS**：自家 parser 逐体遮罩重解析并测体积（1000/8000）；产品级 s10b `/api/export/stp` → 2 MSB / 2 shells / 1 `ADVANCED_BREP_SHAPE_REPRESENTATION`、实体名 `boolean_union` 与 `boolean_union#2`；把该 STEP 交产品 `POST /api/import/stp`（OCCT 权威读回）被拒，原因 **"the STEP payload contains more than one solid (2)"** —— 独立读回器实际数到 2 个 solid（本产品单 handle 策略拒绝多 solid，不是文件缺陷）。 |
| 5 | REPORT 数字与 raw 日志一致 | REPORT §2/§3；`kernel_suite_after_fix.log`、`final_kernel_suite.log`、`final_lang_e2e.log` | **PASS**：`2 passed; 0 failed`；红 `left:1 right:2`；22 个测试目标 82 passed / 0 failed；`final_lang_e2e.log` 1 passed；`git grep -c '#\[test\]' e306129`=106 → `aba17f7`=108 与 REPORT 一致。 |
| 6 | `fixed / resolved / not_covered` 齐全且诚实 | REPORT §5；`docs/evidence/gate_s/report_baseline_v3.json` | **PASS**：fixed=1；resolved=1（冻结 `C-AUDIT-S11-disjoint-shells` 在 v3 基线已 **PASS**：`shell_count_equals_solids observed 2`）；not_covered=2（`C-AUDIT-S11-two-let` / `C-SILENT-unused_solid_dropped` 仍 LIE，属 evaluator/契约多体语义，超出本 WP scope；M02 BOM 归 WP-D2）。v3 基线 `C-AUDIT-S11-two-let` 仍 `volume_expect` LIE，与 REPORT 一致。 |
| 7 | 既有测试一个不少 | `git diff --name-status e306129 aba17f7 -- 'crates/**/tests/**'` | **PASS**：只有 2 个新增测试文件，无既有测试改动。 |
| 8 | scope / 契约 / Gate-S 工具 | `git diff --stat` | **PASS**：产品只改 `brep.rs`/`step_io.rs`；契约 0；`tools/gate_s/**` 0；`case_change_record` 为 additive。 |
| 9 | "单件路径逐字节不变"（REPORT §1-1） | 代码 `brep.rs:2694-2729`、`step_io.rs:999-1012`；测试控制 | **无法核实（低风险）**：没有 byte-identity 测试；代码上单体会得到 1 个分区、面 id 升序与旧 `BTreeMap` 迭代序一致，逻辑等价；单件控制只断言 1 shell / 1 solid。 |
| 10 | faceted 多体路径 | `step_io.rs:793-811`；REPORT 风险 2 | **无法核实（已披露）**：实现存在但无 witness；Gate-S 的 S11 用例走精确路径。 |
| 11 | 潜在组合：`void_shells` 非空 + 多连通体 | `step_io.rs:954-997` | **建议**：writer 先判 `void_shells` 非空 → 只写 `outer_shell` + void（`BREP_WITH_VOIDS`），忽略 shell 分区；若未来出现"多体 + 空腔"的 exact 体，其余体的面会被静默丢弃。当前构造器不可达（`closed_shell_exact_brep` 要求 base 体积匹配，`exact_boolean` 不产生 `void_shells`），建议加 `debug_assert`/显式 `Err` 防未来回归。 |
| 12 | 测试计数健壮性 | 测试 `:91-93`、`:202-203` | **建议**：`count_entity("CLOSED_SHELL(")` 是子串计数，也会统计 `ORIENTED_CLOSED_SHELL(`；本 fixture 无 void 故无影响，未来若夹具含空腔会误判。建议精确匹配实体名或先剔除 `ORIENTED_`。 |
| 13 | fmt / clippy 自查 | REPORT §2 末行 | **无法核实（低）**：REPORT 称 `cargo fmt --check` / `clippy -D warnings` 均 exit 0，但 WP 证据目录无对应 raw 日志（S8 有）；合并门禁 W6b 的 `FMT=0 / CLIPPY_DEFAULT_OCCT=0 / CLIPPY_ANALYTIC=0` 可侧面佐证。 |

## 实测复跑

环境（照任务口径）：

```bash
cd /g/newcad
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1
```

| 构建 | 命令 | 结果原文（尾部） |
|---|---|---|
| default | `cargo test -j 1 -p aether-kernel --test wp_s11_multi_body_shells` | `test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s` |
| analytic | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-kernel --no-default-features --test wp_s11_multi_body_shells` | `test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s` |
| default（端到端，附加） | `cargo test -j 1 -p aether-lang --test wp_s11_multi_body_export` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s` |

独立产品探针（不 import kernel/test 代码，只走 shipped HTTP API；脚本/输出在 `target/tmp/rev_probe*.py|out`，二进制 `target/debug/aether-app.exe` sha256 `c6880a487f75ebed76e03fbfe8fc50f0156b8ab55e95640752afbf003da513bf`）：

- s10b 并集：`/api/evaluate` volume 128,000；`/api/export/stp` 29,147 B，`MANIFOLD_SOLID_BREP(`=2、`CLOSED_SHELL(`=2、`ORIENTED_CLOSED_SHELL(`=0、`BREP_WITH_VOIDS(`=0、`FACETED_BREP(`=0、`ADVANCED_BREP_SHAPE_REPRESENTATION(`=1；文件头为 `AETHER-CAD Industrial Exact B-Rep Export`（解析 writer）；实体名为 `boolean_union` 与 `boolean_union#2`（落盘的探针 STEP：`target/tmp/rev_s11_union_disjoint.stp`）。
- 同文件 `POST /api/import/stp`（OCCT 权威读回）：422 拒绝，原因 `the STEP payload contains more than one solid (2)` —— OCCT 独立读回确认 2 个 solid。
- 单件盒 STEP：1 MSB / 1 shell（与测试控制一致）。

门禁上下文：W6b（`docs/evidence/waves/W6b/gates.summary`）`TEST_ANALYTIC=101 / ALL_GATES=0`，根因是 `aether-kernel-occt/tests/fatal_defects.rs` 未 feature-gate（与本包无关）；Lead 已在 `875d667` 修复并启动 W6c（审查时仍在跑）。本包两条判据在 default / analytic 均绿，且不在 W6b 失败清单内。

## 阻塞项

（无【必修】项。）

- **S1【建议】** faceted 多体路径已实现但无 witness（REPORT 风险 2 已披露）；建议补一条 faceted 多体断言。
- **S2【建议】** `count_entity("CLOSED_SHELL(")` 子串计数会连带 `ORIENTED_CLOSED_SHELL(`；建议精确匹配实体名。
- **S3【建议】** `void_shells` 非空 + 多连通体组合在 writer 中会走 void 分支并忽略分区（当前不可达）；建议加防御断言/显式 `Err`。
- **S4【建议】** "单件逐字节不变"无测试钉住；建议加 byte-identity 断言（同输入两次导出或固定 golden 比对）。
- **S5【建议】** fmt / clippy 结论缺 WP 目录 raw 日志（可用合并门禁补证）。

## 结论

**可信** — 多连通体 STEP 写出的 S11 半边真实修复：2 体 = 2 shell、逐体体积正确，自家 parser 与 OCCT 独立读回均可复现，proven-red / 绿证据与 REPORT 数字一致，two-let 与 M02 残余已如实记 not_covered；S11 register 条目本身仍 open（two-let 残余），本 WP 只关闭其 STEP 多体半边，0 必修项（5 条建议）。
