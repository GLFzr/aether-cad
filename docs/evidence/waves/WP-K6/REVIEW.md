# WP-K6 独立审查（补审查）

> 审查代理：rev-bf1（无实现记忆的独立审查代理，非作者）。
> 审查方式：只读核对实现/测试/证据 + 在当前 master 复跑判据测试。**未修改任何产品代码、测试或其它证据**；本文件是唯一新增内容。
> 审查时 master HEAD：`167f7b1`（K8 合并后）。

## 审查对象与基线（实现 commit、合并 commit、范围）

| 项 | 内容 |
|---|---|
| WP | WP-K6「变换（M11 子集）」：DSL `translate` / `rotate` / `scale` + `GeometryKernelTrait` 两个新方法（两后端实现） |
| fork point | `8fffb25`（`master@8fffb25`，Contract v3.2 之前） |
| 受阻记录 | `ad41e0a`（stop-and-report：trait 定义在契约 crate，红线 2 要求停手上报；Lead 以 **D-017** 追认方案 A 后解冻） |
| 实现 commit | `1e6258c`（实现 + 证据同一提交：contracts/trait/两后端/evaluator/tests/REPORT/proven_red） |
| 合并 commit | `3330e66`（merge `task/WP-K6` 到 master；`git diff 1e6258c 3330e66` 的产品/测试内容即 master 侧改动，K6 自身改动未被改写） |
| V3 §4.3 scope | `crates/aether-lang/**`、`crates/aether-kernel/src/tessellator.rs`、`crates/aether-kernel-occt/src/lib.rs` |
| D-017 授权追加 | `crates/aether-contracts/src/lib.rs`（+2 默认 `Err` 方法、+`ConstructiveOpKind::Transform`）、`docs/evidence/T15.0b_contract.md`（Contract v3.2 附录，只增不改）、`crates/aether-kernel/src/exact_features.rs`、`crates/aether-kernel-occt/src/primitives.rs`、parser/AST/lexer（实际不需要改） |
| 超出 D-017 逐字列表 | `crates/aether-kernel/src/auto_kernel.rs`（+38 行路由）——REPORT §4.3 已自述并请 Lead/审查确认（本审查意见见建议 B4） |
| 契约 | Contract v3.2 附录（`T15.0b_contract.md:450-486`）：D11 方法集 20→22、单位/角度制/容差/诚实条款、`ConstructiveOpKind::Transform`；机器可检形式 `crates/aether-contracts/tests/contract_v3_2.rs` |
| 审查时门禁背景 | `W6c`（HEAD `875d667`）：`FMT / CLIPPY_DEFAULT_OCCT / CLIPPY_ANALYTIC / DOCS_GATE / TEST_DEFAULT_OCCT / TEST_ANALYTIC / TEST_OCCT_CRATES` 全 `0`；`ALL_GATES=0` 仅因 `TESTNAME_MISSING_ANALYTIC_IN_ANALYTIC=63`（OCCT-only 测试名被 analytic 构建有意排除，W0 台账待重采，与本 WP 无关）。K6 测试在 W6c 中：`wp_k6_transforms`（lang）7 tests ok、`wp_k6_transforms_contract` 2 tests ok、`wp_k6_transforms`（OCCT crate）3 tests ok、`wp_k6_transforms_auto` 1 test ok；analytic 下 OCCT-only 两个目标为 0 test（`875d667` 门控）。 |

## 逐条核对表（声明 → 证据位置 → 判定）

| # | 报告/判据声明 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | DSL `translate/rotate/scale` 三算子：`translate(dx,dy,dz)`（含位置参数）、`rotate(axis="x"|"y"|"z", angle=度)`、`scale(factor)`；步类型 `ConstructiveOpKind::Transform`、`feature_name` 保留算子名 | `crates/aether-lang/src/evaluator.rs` `execute_call_on_kernel` 的三个分支 + `transform_base`/`get_scalar_at`/`get_text_at`/`rotation_axis_vector`；测试 `wp_k6_transforms.rs` 7 条、`wp_k6_transforms_contract.rs::transform_steps_are_classified_as_transform` | pass（复跑 7 + 2） |
| 2 | 非法输入显式 `Err`（不静默）：`scale` factor≤0/非有限、`rotate` 未知轴/非有限角、非有限 `translate` delta、无 base solid；每个负向测试配合法近邻 | 上述 evaluator 分支 + tests `non_positive_or_non_finite_scale_is_error` / `unknown_rotation_axis_is_error` / `transform_without_a_solid_is_error`（均含合法近邻 `scale(1.0)`、`rotate(angle=0)`） | pass（复跑绿） |
| 3 | 契约只增不改：trait +2 方法（默认显式 `Err`，不是 `Ok(base_handle)`）、`ConstructiveOpKind::Transform` 变体 | `crates/aether-contracts/src/lib.rs:693-712`（默认实现 `Err("…unsupported by this kernel…")`）；`crates/aether-contracts/tests/contract_v3_2.rs` 3 tests（`default_rotate_solid_is_explicit_unsupported_err`、`default_scale_solid_is_explicit_unsupported_err`、`Transform` serde 往返） | pass（复跑 3/3） |
| 4 | 解析后端：`rotate` 用 `UnitQuaternion`+`Isometry3` 并**保留 `exact_brep`**（等距变换）；`scale` 绕**世界原点**、按类别缩放顶点/解析面参数、`exact_brep = None`（D17 表示诚实，不把未缩放解析体当缩放结果） | `crates/aether-kernel/src/exact_features.rs` `rotate_brep_solid`（约 L1879）/`scale_brep_solid`（约 L1915，`out.exact_brep = None`）；`crates/aether-kernel/src/tessellator.rs` 委托 | pass（代码核对；判据测试覆盖 bbox/体积/面积/质量闭式） |
| 5 | OCCT 后端：`Solid::rotate(origin, axis, rad)` / `Solid::scale(origin, factor)`，返回新 handle；`--no-default-features` 的 shell kernel 显式 `BUILT_WITHOUT_OCCT` | `crates/aether-kernel-occt/src/primitives.rs` `rotate_solid`/`scale_solid`；`crates/aether-kernel-occt/src/lib.rs` trait impl（约 L475/L485）与 shell kernel（约 L777/L787） | pass（OCCT 测试 3 条复跑绿） |
| 6 | AutoKernel 路由：跟随 base handle 归属（解析→解析、OCCT→OCCT），transform 不跨后端、不造桥、不写 `FallbackRecord` | `crates/aether-kernel/src/auto_kernel.rs` `rotate_solid`/`scale_solid`（约 L1176/L1193）；测试 `wp_k6_transforms_auto.rs`（解析/OCCT 归属 + `fallbacks().is_empty()`） | pass（复跑 1/1） |
| 7 | 判据真实断言（非空转/自证）：`translate_then_measure_is_exact`（bbox/centroid 精确到 1e-9、体积 rel 1e-12、水密）；`rotate_preserves_volume`（90° bbox 手算 + 37°/180° 体积 rel 1e-12 + 质心到 z 轴距离不变）；`scale_sets_bbox`（factor=2：体积 ×8、面积 ×4、bbox ×2、mass 25.12 kg；factor=0.5 反向） | `crates/aether-lang/tests/wp_k6_transforms.rs` 三条判据（闭式期望值） | pass（复跑 7/7） |
| 8 | 精度口径披露：解析路径 rel 1e-12、OCCT 路径 rel 1e-6（GProp/`BRepBuilderAPI_Transform` 数值差），解析容差**不得**放宽到 OCCT 容差 | REPORT §2 判据 2/7、§4.2；`T15.0b_contract.md:484`（v3.2 §6）；两条测试文件头注释 | pass（口径写清且测试分别按 1e-12 / 1e-6 断言） |
| 9 | 两条判据（translate/rotate/scale 三条）有 proven-red：fork-point 产品代码上 `0 passed; 7 failed`、exit 101，原因是 evaluator 对三算子 `Unsupported AetherScript pipeline operation '<op>'` | `proven_red.json`（`pre_fix_product_commit=8fffb25`、`exit_code=101`、`result_line`、7 条 failure message）；REPORT §3 | pass（机读记录完整；但**无 raw 日志**，且 kernel 级方法在 fork-point 不存在无法编译——REPORT §3 已说明，见建议 B2/B6） |
| 10 | 套件数字：`cargo test -p aether-lang -p aether-kernel` = 87 passed（21 binaries）；`cargo test -p aether-kernel-occt --features occt` = 84 passed（13 binaries）；fmt/clippy 全 workspace 通过 | REPORT §2 判据 5/6、§4.4 | **无法核实**（`docs/evidence/waves/WP-K6/` 只有 REPORT/proven_red/blocker，无 `raw/` 或套件日志；当前 master 已有后续 WP，无法复现冻结时计数） |
| 11 | 三个数 `fixed / resolved / not_covered` | REPORT 全文（115 行）**无这三个数**；`proven_red.json`/`blocker.json` 亦无 | **fail**（V3 §1「三个数必须同时出现」、§3 四件套第 4 件；见必修 B1） |
| 12 | Gate-S 用例 + `case_change_record` | `docs/evidence/waves/WP-K6/` 无 gate_s 草案；`docs/evidence/gate_s/case_change_records/` 无 WP-K6 记录；REPORT §5-4 称「按 D-009，W1/W2 期间 WP 的 Gate-S 用例由统一补录任务完成」 | **fail**（D-009 只覆盖 W0/W1 的 S1/S3/S5/S6/S10/D1 六个 WP，K6 不在其中；且 K6 基线 `8fffb25` 时 Gate-S v2 仪器已存在。见建议 B3） |
| 13 | 既有测试 0 修改/0 删除/0 放宽、`baseline_changes/ledger.jsonl` 无条目 | `git show 1e6258c --name-only`：测试只新增 5 个文件、未改既有测试；`grep -n 'K6' docs/evidence/baseline_changes/ledger.jsonl` 为空 | pass |
| 14 | `ConstructiveOpKind` 新变体无穷尽 match 破坏 | `boolean.rs` `clauses_for` 与 `brep.rs` `match op` 均带 `_ => Err(...)` 兜底（提交时 `brep.rs` 约 L2001/L2096）；当前 workspace 编译/clippy 通过（W6c `CLIPPY_DEFAULT_OCCT=0`） | pass |
| 15 | 改动文件计数「9 个改动 + 5 个新增测试」 | REPORT §4.1 表：8 个文件（contracts/lib.rs、T15.0b、evaluator、exact_features、tessellator、auto_kernel、primitives、occt/lib.rs）+ 5 个新测试 | pass（内容对；计数 9 应为 8，见建议 B5） |

## 实测复跑

环境：Windows；`cargo`/`rustc` 1.99.0；`-j 1`、`RUST_TEST_THREADS=1`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；日志 `target/tmp/review_bf1/`（不入库）。树：`167f7b1`；K6 五个测试文件与 merge `3330e66` 相比只有 Lead 门禁卫生提交 `875d667` 给 `crates/aether-kernel-occt/tests/wp_k6_transforms.rs` 加的 1 行文件级 `#![cfg(feature = "occt")]`，断言未变。

| # | 命令 | 实测 |
|---|---|---|
| 1 | `CARGO_TARGET_DIR=G:/newcad/target cargo test -j 1 -p aether-lang --test wp_k6_transforms --test wp_k6_transforms_contract` | **7 passed / 0 failed**（三条判据 + 位置参数 + 2 条非法输入）+ **2 passed / 0 failed**（Transform 归类、kernel NaN/零轴守卫），exit 0 |
| 2 | `cargo test -j 1 -p aether-contracts --test contract_v3_2` | **3 passed / 0 failed**，exit 0 |
| 3 | `cargo test -j 1 -p aether-kernel-occt --features occt --test wp_k6_transforms` | **3 passed / 0 failed**，exit 0 |
| 4 | `cargo test -j 1 -p aether-kernel --features occt --test wp_k6_transforms_auto` | **1 passed / 0 failed**，exit 0 |
| 5 | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-lang --no-default-features --test wp_k2_local_selectors --test wp_k6_transforms --test wp_k6_transforms_contract` | wp_k6：**7 + 2 passed / 0 failed**，exit 0（解析后端/无 OCCT 配置） |
| 6 | 门禁交叉核对：`docs/evidence/waves/W6c/gates.log` | `wp_k6_transforms`（lang）7 tests ok（`gates.log:1216-1218` 段）、`wp_k6_transforms_contract` 2 tests ok、`wp_k6_transforms`（OCCT crate）3 tests ok、`wp_k6_transforms_auto` 1 test ok（`gates.log:850-852`）；`TEST_DEFAULT_OCCT=0`、`TEST_ANALYTIC=0`、`TEST_OCCT_CRATES=0` |

注：本轮 analytic 首跑曾因 `target/analytic` 中 K8 合并前的陈旧 `aether-contracts` rlib 报 `E0425 NurbsPatchInput`；K8 合并后重建即通过（上表第 5 行）。该现象与 K6 无关，已排除。

## 阻塞项

| 编号 | 级别 | 内容 |
|---|---|---|
| K6-B1 | **【必修】** | **REPORT 缺 `fixed / resolved / not_covered` 三个数**。V3 §1 报数规则要求三者同时出现（「只报 resolved 说成修好了视为报告作废」），§3 四件套第 4 件也明确要求；本 REPORT 115 行全文无此三数。必须由 WP 负责人/Lead 补写（按实际口径，如 fixed=3 / resolved=3 / not_covered=…，并注明 M11 子集范围与 auto_kernel 授权状态），否则该 WP 报告不合规、不能据此关闭。 |
| K6-B2 | 【建议】 | **证据缺 raw 日志**：`docs/evidence/waves/WP-K6/` 只有 `REPORT.md`、`proven_red.json`、`blocker.json`，没有 `raw/`；REPORT §2 的套件数字（87/84）、判据 8 的 `git diff` 结论、§4.4 的 fmt/clippy 通过均无原始日志可复核。proven_red.json 满足四件套第 3 件的最低形式（commit sha + exit code + 输出摘要），但建议补采/附上当时的运行日志（补跑只能得到当前 master 数字，需注明口径）。 |
| K6-B3 | 【建议】 | **Gate-S 用例缺失且豁免引用不当**：REPORT §5-4 引用 D-009 作为豁免，但 `LEAD_DECISIONS.md` D-009 只覆盖 W0/W1 期间 6 个 WP（S1/S3/S5/S6/S10/D1），K6 是 K 波次产品路径 WP；且其基线 `8fffb25` 时 Gate-S v2 仪器已在 master。建议按 WP-K2/WP-K4 先例补 Gate-S draft（如 translate/rotate/scale 的 bbox/体积断言）+ `docs/evidence/gate_s/case_change_records/WP-K6.json`，或由 Lead 出书面豁免。 |
| K6-B4 | 【建议】 | **D-017 未逐字授权的 `auto_kernel.rs`（+38 行）需 Lead 追认**。审查确认该改动是「两后端都实现」判据在产品路径上的最小必要条件（`AutoKernel` 是 OCCT feature 下 evaluator 实际持有的 `&dyn GeometryKernelTrait`；不路由则 OCCT 句柄的 rotate/scale 落到默认 `Err`），形式与既有 `translate_solid`/`mirror_solid` 一致，不跨后端、不造桥、不写 `FallbackRecord`；建议 Lead 以 D-0xx 追认，而不是回退。 |
| K6-B5 | 【建议】 | 报告/语法小瑕疵：① §4.1「9 个改动」实为 **8 个文件**（7 代码 + 1 契约文档）；② DSL 对缺省参数静默取默认值（`rotate` 缺 `axis` → `"z"`、缺 `angle` → `0`，`translate` 缺 delta → 0，`scale` 缺 `factor` → 1.0），因此 `scale()` / `rotate()` 可静默成为 no-op，且拼错参数名会被忽略；建议对 transform 的必填参数显式要求，或在 Contract v3.2 附录写明默认值（D17「不得静默 no-op」精神）。 |
| K6-B6 | 【建议】 | proven-red 层级说明：kernel 级 trait 方法在 fork-point 不存在，kernel 测试无法在修复前编译，DSL 级红是可得的最强证据（REPORT §3 已写明）；接受，但建议在报告里同时注明「kernel/OCCT 级绿测无法在 pre-fix commit 复现」这一限制。 |

## 结论

**有条件可信。**

理由：代码与判据测试经独立复跑验证可信——三条判据都是闭式几何断言（体积/bbox/面积/质量、90°/37°/180° 旋转、factor 2/0.5 双向），两后端与 AutoKernel 路由、契约默认 `Err` 和非法输入拒绝均真实覆盖，解析容差 1e-12、OCCT 容差 1e-6 的口径在报告与契约中写清且未被放宽；但 **REPORT 缺 V3 强制要求的三段报数（必修 B1）**、证据无 raw 日志、Gate-S 用例缺失，属报告/证据合规缺口，需补正后才能转为「可信」。
