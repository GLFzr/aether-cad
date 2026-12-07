# WP-K2 独立审查（补审查）

> 审查代理：rev-bf1（无实现记忆的独立审查代理，非作者）。
> 审查方式：只读核对实现/测试/证据 + 在当前 master 复跑判据测试。**未修改任何产品代码、测试或其它证据**；本文件是唯一新增内容。
> 审查时 master HEAD：`167f7b1`（K8 合并后）；审查证据命令见 §3。

## 审查对象与基线（实现 commit、合并 commit、范围）

| 项 | 内容 |
|---|---|
| WP | WP-K2「DSL 局部选择（B5 真正的解）」+ A10 另一半 + 契约 v3.3 `WithinBox`（D-025/D-026 解冻增补） |
| 实现 commit | `4e65fa1`（第一版：`within_sphere`/`normal_parallel` DSL 暴露、parser `axis_max` 默认 `top_k = 0` 极值集、两 selector 后端语义对齐）；`23c4fb5`（解冻增补：契约 v3.3 `WithinBox`、严格轴解析、含孔件 5 边披露测试） |
| 证据 commit / 分支 tip | `76398a8`（refreeze tip；`git diff 23c4fb5 76398a8 -- crates/` 为空，仅证据） |
| 合并 commit | `f88b3f3`（merge `task/WP-K2` 到 master；第二父 `76398a8`，第一父 `2b6ecbe`） |
| proven-red 基线 | `92af7b5`（首轮红基线）、`cb7dcac`（解冻增补的 red 基线） |
| V3 §4.3 scope | `crates/aether-lang/src/{parser.rs,evaluator.rs}` |
| 实际改动面 | `crates/aether-lang/src/parser.rs`（+437 行量级）、`crates/aether-kernel/src/selector.rs`、`crates/aether-kernel-occt/src/selector.rs`、`crates/aether-contracts/src/lib.rs`（仅新增 `WithinBox`，D-025 授权）、`docs/evidence/T15.0b_contract.md`（仅追加 v3.3 附录）、2 个新测试文件、Gate-S draft/record 与本 WP 证据。**`evaluator.rs` 零改动**（`Expr::Selector` 原本就原样透传，报告 §1.5 的说法经 commit stat 核实） |
| 审查时门禁背景 | `W6c`（HEAD `875d667`）：`FMT / CLIPPY_DEFAULT_OCCT / CLIPPY_ANALYTIC / DOCS_GATE / TEST_DEFAULT_OCCT / TEST_ANALYTIC / TEST_OCCT_CRATES` 全 `0`；`ALL_GATES=0` 只因 `TESTNAME_MISSING_ANALYTIC_IN_ANALYTIC=63`——这 63 个名字是 OCCT-only 测试名（本 WP 无关，见 §3），属门禁台账口径问题而非产品缺陷。 |

## 逐条核对表（声明 → 证据位置 → 判定）

| # | 报告/判据声明 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | `within_sphere` / `normal_parallel` / `within_box` 由 parser 暴露，参数按长度字面量解析（mm/cm/m/in），非法参数编译期拒绝 | `crates/aether-lang/src/parser.rs`（`within_sphere` 分支、`parse_axis_extreme`、`parse_within_sphere_args`/`parse_within_box_args`、`parse_axis_vec`）；`crates/aether-lang/tests/wp_k2_local_selectors.rs:439-520` 的 `invalid_local_selector_arguments_are_errors`（16 条负例，含 `+Q`/零轴/`top_k=0`/倒置盒/角度单位） | pass（解析断言真实；复跑绿） |
| 2 | `within_sphere_narrows_to_8_edges` 真实断言（非空转/自证）：15 边夹具 → 8 边；6 条直线边的中点用夹具闭式值逐一比对；2 条圆棱长度 = 2π·12 | `crates/aether-lang/tests/wp_k2_local_selectors.rs:117-258` | pass（复跑 5/5） |
| 3 | `local_selector_is_available_in_dsl` 端到端：`edges(convex && within_sphere(...))` 圆角 + `faces(normal_parallel(+Z))` 抽壳，卷 73,068 mm³ 闭式 ±0.05 | 同文件 `:263-350` | pass（复跑绿） |
| 4 | A10 另一半：`faces(axis_max(+Z))` 默认 = 极值集（盒+孔 1 个顶面），显式 `top_k = 4` 保留旧语义，盒上 `edges(axis_max(+Z))` 仍是 4 条并列顶棱 | parser `EXTREME_SET_TOP_K` 哨兵 + 两后端 `apply_extreme`；测试 `faces_axis_extreme_returns_extreme_faces_only`；kernel `axis_extreme_extreme_set_selects_only_extreme_elements` | pass（复跑绿） |
| 5 | D-026 要求的「含孔件 5 条并列边」披露必须显式钉住（不许静默变化）：默认极值集在含孔件上 = 4 顶棱 + 1 顶孔圆棱 = 5 条，显式 `top_k = 4` 仍 4 条 | 测试 `axis_max_on_a_bored_plate_selects_the_tied_bore_rim`（`crates/aether-kernel/tests/wp_k2_selector.rs:719-799`）+ 两后端披露用例 `bored_plate_axis_max_disclosure_matches_occt_backend`；REPORT §1.3、§2 行 3、§5-1 | pass（复跑 12/12 含该披露用例） |
| 6 | 严格轴解析（Lead 审查 b）：`axis_max/axis_min/parallel/normal ~` 的未知/零/非有限轴 → 编译错（此前静默落 `+Z`），两后端 `AxisExtreme` 零轴都 `Err` | `parser.rs` `parse_axis_vec`/`parse_axis_unit_vector`；负例 16 条；`red_strict_axis_lang.log`/`red_strict_axis_kernel.log`；kernel 测试 `axis_extreme_rejects_degenerate_axis` | pass |
| 7 | 两后端一致性：同一球窗口在解析/OCCT 上选同 8 边（直线中点一致、圆棱长度 1e-3 相对）；`WithinSphere` 退化球两后端 `Err`；`WithinBox` 代表点包含两后端一致 | `wp_k2_selector.rs` 的 `#[cfg(feature="occt")]` 用例（`occt_backend::within_sphere_narrows_to_8_edges_on_both_backends`、`occt_backend_within_box::within_box_selection_matches_occt_backend` 等） | pass（复跑 `--features occt` 12/12） |
| 8 | proven-red 在 `92af7b5`/`cb7dcac` 上红：DSL `Unknown selector predicate 'within_sphere'`、A10 `4 != 0`、后端 `top_k=0` 返回空集、负半径静默 `Ok([])`、`WithinBox` 契约缺失 `E0599`、严格轴静默成功 | `raw/red_lang.log`、`raw/red_kernel_default.log`、`raw/red_kernel_occt.log`、`raw/red_within_box_*.log`、`raw/red_strict_axis_*.log`；`proven_red.json`（含 commit sha/exit code/输出摘要） | pass（原始日志与机读记录一致） |
| 9 | 产品级 proven-red（Gate-S v2 仪器实跑）：无 WP-K2 的 master 构建上 4 条 draft = `refused / lie / lie / refused`，本 WP 构建上 `pass / pass / pass / pass` | `gate_s_draft_case_run_baseline.json` / `gate_s_draft_case_run.json`（带 `binary_sha256`、`tested_source_commit`、`binary_role`）；`gate_s_case_draft.json`；`docs/evidence/gate_s/case_change_records/WP-K2.json` | pass（逐条核对一致；draft 未并入 `tools/gate_s/cases/**`，见建议 B3） |
| 10 | 套件数字：6 套件合计 378 passed / 0 failed（lang 34、kernel 86、lang+occt 34、kernel+occt 118、occt crate 90、contracts 16） | `raw/d2_lang.log`（34）、`d2_kernel.log`（86）、`d2_lang_occt.log`（34）、`d2_kernel_occt.log`（118）、`d2_occt_crate.log`（90）、`d2_contracts.log`（16）；`d2_combined_lang_kernel.log`（120） | pass（逐文件求和 378，与报告一致；为冻结时数字，当前 master 因后续 WP 更大） |
| 11 | 既有测试 0 修改/0 删除/0 放宽；`baseline_changes/ledger.jsonl` 无新增 | `git show 4e65fa1 --name-only`、`git show 23c4fb5 --name-only` 仅新增两个 WP-K2 测试文件；`grep -n 'K2' docs/evidence/baseline_changes/ledger.jsonl` 为空 | pass |
| 12 | 三个数 `fixed = 4/4`、`resolved = 4/4`、`not_covered = 0` | REPORT 开头第 18 行；口径说明见 REPORT §5-6 | pass（有口径注记；见建议 B1） |
| 13 | 报告自检「面积≈7549.47」 | 仅见 REPORT §2 行 3；raw 日志与测试断言用的是闭式 8000−π·144≈7547.61（±10 mm² 容差） | 无法核实（低风险：数值差异来自多边形化孔口的实测面积，不影响判定；建议 B4） |

## 实测复跑

环境：Windows；`cargo`/`rustc` 1.99.0；全部 `-j 1`、`RUST_TEST_THREADS=1`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；日志在 `target/tmp/review_bf1/`（不入库）。树：`167f7b1`（判据测试文件与 merge `f88b3f3` 后逐字节一致）。

| # | 命令 | 实测 |
|---|---|---|
| 1 | `CARGO_TARGET_DIR=G:/newcad/target cargo test -j 1 -p aether-lang --test wp_k2_local_selectors` | **5 passed / 0 failed / 0 ignored**，exit 0（`within_sphere_narrows_to_8_edges`、`local_selector_is_available_in_dsl`、`faces_axis_extreme_returns_extreme_faces_only`、`within_box_narrows_to_corner_faces`、`invalid_local_selector_arguments_are_errors` 全 ok） |
| 2 | `cargo test -j 1 -p aether-kernel --test wp_k2_selector` | **6 passed / 0 failed**，exit 0 |
| 3 | `cargo test -j 1 -p aether-kernel --features occt --test wp_k2_selector` | **12 passed / 0 failed**，exit 0（含两后端 8 边一致、5 边披露、within_box 跨后端、退化轴） |
| 4 | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-lang --no-default-features --test wp_k2_local_selectors` | **5 passed / 0 failed**，exit 0（解析后端/无 OCCT 配置） |
| 5 | 门禁交叉核对：`docs/evidence/waves/W6c/gates.summary` + `gates.log` | `TEST_DEFAULT_OCCT=0`（默认工作区套件含 `wp_k2_selector` 12 tests、`wp_k2_local_selectors` 5 tests 全 ok）、`TEST_ANALYTIC=0`、`TEST_OCCT_CRATES=0`、`CLIPPY_ANALYTIC=0`；`ALL_GATES=0` 仅因 `TESTNAME_MISSING_ANALYTIC_IN_ANALYTIC=63`（这 63 个名字是 `aether-kernel-occt` 的 OCCT-only 测试，`875d667` 按其 feature 门控后从 analytic 列表移除；`docs/evidence/waves/W0` 的 analytic 台账基线待重采，与本 WP 无关） |

## 阻塞项

| 编号 | 级别 | 内容 |
|---|---|---|
| K2-B1 | 【建议】 | 三个数是「本 WP 动作」口径（within_sphere / normal_parallel / within_box / A10 默认 = 4 项），不是 register 条目口径：register 口径下 **R05 的「曲面上的 `normal_parallel`」半**（解析侧返回布尔 vs OCCT 直接 `Err`）与 **Vertices 域**仍未覆盖。REPORT §5-6/§5-7 已如实披露并请 Lead 按 register 口径另算；建议 Lead 记账时把 R05 标 partial，并在三个数旁加注口径，避免 `4/4 + not_covered=0` 被误读为 R05 整体修好。 |
| K2-B2 | 【建议】 | scope 记录：V3 §4.3 的 scope 列只写 `aether-lang/src/{parser.rs,evaluator.rs}`，实际改了两个 selector 后端与契约（契约由 D-025 授权、后端语义由 D-026 追认）。REPORT §4 的文件表列出了改动，但没有像 WP-K6 §4.3 那样单列「scope 例外/授权依据」段落；建议补一句授权引用，便于 Lead 门禁核对。 |
| K2-B3 | 【建议】 | Gate-S 的 4 条用例仍是 draft（`case_change_records/WP-K2.json` 自述 draft-only、「ready to append when the v2 corpus is next revised」），未并入 `tools/gate_s/cases/**`；建议下一次 corpus 修订时并入（红线 3 下当前处理合规）。 |
| K2-B4 | 【建议】 | 报告 §2 行 3 的「面积≈7549.47」无法从 raw/测试复核（测试断言的是闭式 8000−π·144≈7547.61 ±10 mm²）；属测量值与闭式值的多边形化差异，不影响判定，但建议报告引用可复核的断言数字。 |

## 结论

**可信（0 个代码级阻塞项，4 项证据/记账建议）。**

理由：两个判据测试与 A10/WithinBox 附加判据都是真实断言（闭式几何 + 解析期谓词断言，非空转/自证），在当前 master 上默认、OCCT、analytic 三种配置复跑全绿；proven-red（两轮基线）与产品级 Gate-S 证据齐全且可逐条核对；top_k=0 极值集语义（D-026 要求的含孔件 5 边变化）、严格轴行为变化、register 口径均已在报告显式披露，未见静默放宽或隐藏覆盖缺口。
