# WP0.1（契约勘误 v3：D7.7 修订 / D10 澄清 / 新增 D17）独立审查报告

> 审查对象：WP0.1（合并提交 `cf30668` on `master`，分支提交 `7c222b7` → `e9bd294`，合并基线 `e915490`，分支起点 `0f8e5cc`）
> 审查快照：仓库当前 `HEAD = 23e8b48`；同时在可抛弃 detached worktree 中于合并态 `cf30668` 独立复跑与做对抗性变异验证
> 审查方式：无历史记忆独立审查（只读核验 git 历史与全部交付物、核对 `T15.0b_contract.md` / `contract_v3.rs` / `tests/contract_v3.rs` / `clause_to_test.md` / `REPORT.md`、在私有 `CARGO_TARGET_DIR=G:\newcad\target\rev\wp01` 下以 `-j 1` 复跑 `cargo test` / `fmt` / `clippy`、并在 detached worktree 上复现全部 4 次对抗性变异后还原清理）。**未修改任何产品代码、契约正文或既有文件**；仓库内唯一写入文件为本 `REVIEW.md`，临时构建目录 `G:\newcad\target\rev\wp01` 与临时 worktree 已在审查结束时清除。

---

## ① 判定

**可信（0 个阻塞项；4 条非阻塞观察与 1 节 `cf30668..HEAD` 演进核对说明）。**

理由：

1. **纯契约包边界严守、D1–D16 正文零改动**：`git diff --numstat e915490..cf30668`（与 `0f8e5cc..e9bd294` 逐行一致）仅涉及 **18 个文件**，且全部为纯追加（`-0` 删行）：`docs/evidence/T15.0b_contract.md`（+118 / −0）、`crates/aether-contracts/src/lib.rs`（+12 / −0）、`crates/aether-contracts/src/contract_v3.rs`（+640 / −0）、`crates/aether-contracts/tests/contract_v3.rs`（+592 / −0）以及 `docs/evidence/waves/WP0.1/` 下 14 份证据文档；`crates/aether-kernel*`、`aether-lang`、`aether-app`、`aether-mcp`、`aether-assembly`、`aether-render`、`aether-decompiler`、`aether-math`、`tools/**`、`apps/**` 均为 **0 行改动**。经逐行比对，`0f8e5cc`/`e915490` 的 D1–D16 正文与旧 `## 附：本契约不解决的问题` 在 `cf30668` 与 `HEAD (23e8b48)` 中均逐字节保留。
2. **扩范围与 proven-red 豁免均有 Lead 书面追认，4 项审查整改均已落地**：`NEXT_ROUND_PLAN_V3.md` §4.1 原列 scope 仅 `T15.0b_contract.md`，`LEAD_DECISIONS.md` **D-007** 已追认在 `crates/aether-contracts/**` 新增可执行形式与验证测试；**D-008** 追认纯契约包以对抗性变异替代 `proven_red.json`。commit 2（`e9bd294`）针对前期审查指出的 4 项问题（D10 六通道措辞、`clause_to_test.md` §4 改用真实 V3 计划测试名并标明未创建、`Percent` `0..=100` 上界校验 `AccuracyPercentOutOfRange`、内存态 `validate_in_memory()` 强制 `schema == None` 否则 `SchemaClaimedWithoutFile`）全部在代码、契约正文与测试中真实落地。
3. **测试可独立复现且全部对应契约条款**：在私有 `CARGO_TARGET_DIR=G:\newcad\target\rev\wp01` 下，`cargo test -j 1 -p aether-contracts` 于 `cf30668` 实测 `13 passed / 0 failed`（默认与 `--no-default-features` 口径相同，因 `crates/aether-contracts/Cargo.toml` 无可选 feature），于 `HEAD (23e8b48)` 实测 `16 passed / 0 failed`（含 WP0.1 的 13 个 `contract_v3` 测试与后续 WP-K6 新增的 3 个 `contract_v3_2` 测试）；`cargo fmt --check` 与 `cargo clippy --all-targets -- -D warnings` 均退出 0。13 个测试名与 `T15.0b_contract.md` §`Contract v3`、`contract_v3.rs` 模块文档、`tests/contract_v3.rs`、`clause_to_test.md` 及 `REPORT.md` 完全一致。
4. **对抗性变异证据非空转且可复现**：经代码审读并在 `cf30668` 的 detached worktree 中逐一复现 `mutation1..4.log` 对应的 4 处变异，每项变异均精确使对应测试失败（`exit=101`，`12 passed; 1 failed`），sha256（LF 规范化 `50e835e2908796fb04e9a21bf0ed1ad7faaf9e94eb6013b21a12c78366a4dd72`）还原后恢复 `13 passed / 0 failed`。`aether-contracts` 原先为 0 测试，WP0.1 未删除、跳过或放宽任何既有测试（`docs/evidence/baseline_changes/ledger.jsonl` 无需 WP0.1 条目）。

---

## ② `NEXT_ROUND_PLAN_V3.md` / `REPORT.md` 逐项核查表

| 核查项 | `REPORT.md` / 计划声称 | 独立核验实测（git / 代码 / 运行输出） | 结论 |
|---|---|---|---|
| 合并边界与改动范围 | 基线 `0f8e5cc`；`e9bd294` 修复；0 行产品代码改动 | `cf30668` 父提交为 `e915490`（`0f8e5cc..e915490` 在 WP0.1 路径无 diff）与 `e9bd294`；`git diff --numstat e915490..cf30668` 与 `0f8e5cc..e9bd294` 完全一致，共 18 个文件、全部 `-0` 删行；产品 crate 0 改动（注：`changed_files.txt`/`diff_numstat.txt` 有轻微软滞后，见 §④-1） | 通过（带注记） |
| 扩范围与免除 proven-red 合规性 | Lead 已书面追认（D-007 / D-008） | `docs/evidence/waves/LEAD_DECISIONS.md` **D-007**（`:30-34`）追认 `crates/aether-contracts/**` 扩范围；**D-008**（`:35-37`）追认文档/契约包以对抗性变异替代 `proven_red.json` | 一致 |
| `T15.0b_contract.md` D1–D16 只增不删 | D1–D16 正文未动，头部追加 1 行，`## Contract v3` +118 / −0 | Python 逐行比对：`0f8e5cc` 第 1–6 行与 `cf30668` 相同，第 7 行插 `v2 → v3 的改动`，原 D1–D16 正文（`0f8e5cc` L7–271 == `cf30668` L8–272）与旧附录（`0f8e5cc` L272..EOF == `cf30668` L390..EOF）逐字一致；`HEAD` 中 v3 段落（L274–390）与 D1–D16 仍完整未动 | 一致 |
| 条款 ①：D7.7 修订 `EdgeParallel` | 非直线边 `Ok(false)`、退化边仍 `Err`、直线边双向容差 `[0,90]` / `[0,180]`；3 个测试 | `contract_v3.rs:26-124` 实现 `EdgeStraightness::{Straight, NonStraight, Degenerate}` 与 `evaluate_edge_parallel`；`Degenerate` 最先判 `Err`，`NonStraight` 先于角度判 `Ok(false)`（`NaN` 角度亦不报错），`Straight` 校验有限性与范围并归约 `>90` 角度。`tests/contract_v3.rs:41-101` 3 个测试全覆盖 | 一致 |
| 条款 ②：D10 澄清只读诊断访问器 | `KernelReadOnlyDiagnostics`（`fallbacks` / `backend_of` / `with_analytic_solid`），六通道措辞，2 个测试 | `contract_v3.rs:130-191` 冻结 `&self` trait 与关联类型；`with_analytic_solid<R>(&self, handle: u64, f: impl FnOnce(&Self::AnalyticSolid) -> R) -> Option<R>` 利用无生命周期绑定泛型返回值在类型层禁止引用逃逸；文档明确六条解析专属通道（IGES / HLR / section / continuity / curvature / SDF）。`tests/contract_v3.rs:177-270` 以 `MockDiagnosticsKernel` 验证只读性与 OCCT/未知句柄不执行闭包 | 一致 |
| 条款 ③：D17 表示诚实五字段 | 五字段 JSON 固定；`degraded` 因果互斥；`FacetedBrep`/`Unknown` 必降级；`Percent` `0..=100`；文件/内存两半 schema 校验；8 个测试 | `contract_v3.rs:197-640` 冻结 `RepresentationHonesty` 五字段及常量 `REPRESENTATION_HONESTY_FIELDS` / `SNAPSHOT_HONESTY_FIELD`；`validate()`（`:532-573`）强制 rules 1–4 含 `Percent > 100 -> AccuracyPercentOutOfRange`；`validate_in_memory()`（`:582-588`）先调 `self.validate()?` 再强制 `schema.is_none()`（否则 `SchemaClaimedWithoutFile`，不豁免 `degraded=true`）；`validate_schema_against_step()`（`:592-603`）比对 `step_file_schema(step_bytes)`。`tests/contract_v3.rs:292-592` 8 个测试全覆盖 | 一致 |
| `clause_to_test.md` §1–§4 对账 | §1–§3 列 13 个已运行测试；§4 列 V3 §4 真实名且标「未创建」，单列 3 个审计建议名 | §1–§3 的 13 个名字与 `tests/contract_v3.rs` 13 个 `#[test]` 100% 匹配；§4 所列 10 个后续测试名（`edge_parallel_matches_analytic_backend` 等）经脚本检索全部真实存在于 `NEXT_ROUND_PLAN_V3.md` §4，且全部标为「未创建」；3 个仅见于 `FEASIBILITY_AUDIT.md` §C5 的建议名已单列并声明不作已登记测试 | 一致 |
| 独立运行 `cargo test` / `fmt` / `clippy` | 13 passed / 0 failed；`fmt`/`clippy` EXIT=0 | 在 `CARGO_TARGET_DIR=G:\newcad\target\rev\wp01` 实跑：`cf30668` 下 `contract_v3` **13/13 PASS**；`HEAD` 下默认与 `--no-default-features` 均为 **16/16 PASS**（13 `contract_v3` + 3 `contract_v3_2`）；`cargo fmt --check` EXIT=0；`cargo clippy --all-targets -- -D warnings` EXIT=0 | 一致 |
| 既有测试零删除/零放宽 | `aether-contracts` 原 0 测试，0 删除/0 ignore/0 放宽 | `git grep "#[test]" e915490 -- crates/aether-contracts/` 无命中（原 0 测试）；`tests/contract_v3.rs` 无 `#[ignore]`；既有冲突测试 `edge_parallel_on_a_circular_edge_is_an_error_not_false` 未动，已诚实交 WP-K1（`REPORT.md` §5.1） | 一致 |

---

## ③ 对抗性变异独立复现记录

在可抛弃 detached worktree（`G:\newcad\target\rev\wp01_wt`，检出 `cf30668`，使用私有 `CARGO_TARGET_DIR=G:\newcad\target\rev\wp01`）上对 `crates/aether-contracts/src/contract_v3.rs` 逐一复现 4 项变异（每次变异后立即原样恢复字节再跑下一项）：

- 基线校验：`contract_v3.rs`（LF 规范化）SHA256 = `50e835e2908796fb04e9a21bf0ed1ad7faaf9e94eb6013b21a12c78366a4dd72`（与 `mutation_check.log` 的 `orig_sha` 完全一致）；变异前 `13 passed; 0 failed`。

| 编号 | 对应条款 / 变异点（`contract_v3.rs`） | 实测结果（`cargo test -j 1 -p aether-contracts`） | 对照 `mutation1..4.log` |
|---|---|---|---|
| **M1** | D7.7（`:106-108`）：`EdgeStraightness::NonStraight` 分支 `Ok(false)` → `Err(DegenerateEdge)` | `exit=101`，`12 passed; 1 failed`；失败测试：`edge_parallel_curved_edge_is_false_not_error` | 与 `mutation1.log` 完全一致 |
| **M2** | D17 规则 1（`:533-538`）：删去 `(true, None)` / `(true, Some(blank))` 校验 | `exit=101`，`12 passed; 1 failed`；失败测试：`representation_honesty_requires_reason_when_degraded` | 与 `mutation2.log` 完全一致 |
| **M3** | D17 规则 3（`:557-559`）：删去 `AccuracyUnit::Percent && value > 100.0` 上界校验 | `exit=101`，`12 passed; 1 failed`；失败测试：`accuracy_percent_is_bounded_to_0_100` | 与 `mutation3.log` 完全一致 |
| **M4** | D17 规则 4（`:584-586`）：删去 `validate_in_memory()` 中的 `self.schema.is_some()` 拒绝 | `exit=101`，`12 passed; 1 failed`；失败测试：`in_memory_result_must_not_claim_a_schema` | 与 `mutation4.log` 完全一致 |

- 全部恢复校验：还原后 SHA256（LF）= `50e835e2908796fb04e9a21bf0ed1ad7faaf9e94eb6013b21a12c78366a4dd72`（一致），复跑 `cargo test -j 1 -p aether-contracts` 返回 `EXIT=0`（`13 passed; 0 failed`）。随即卸载并删除临时 worktree `G:\newcad\target\rev\wp01_wt`。

---

## ④ 非阻塞发现与 `cf30668 → HEAD (23e8b48)` 演进说明

### 4.1 非阻塞小瑕疵（均不影响 WP0.1 结论，仅留档备查）

1. **证据快照文件轻微滞后于 `e9bd294` 末次提交**：
   - `docs/evidence/waves/WP0.1/changed_files.txt` 第 2–16 行未列 `crates/aether-contracts/src/lib.rs`、`mutation3.log`、`mutation4.log`，第 19–34 行补了 `lib.rs` 但仍缺 `mutation3.log`/`mutation4.log`；
   - `docs/evidence/waves/WP0.1/diff_numstat.txt` 同样未列 `mutation3.log`/`mutation4.log`，且自记 `diff_numstat.txt` 为 `1 0`（实际为 36 行）；
   - `REPORT.md:3` 仅写分支基线 `0f8e5cc`，而合并父提交 `cf30668^1` 为 `e915490`（`0f8e5cc..e915490` 对 WP0.1 全部路径零差异）。实际 `git diff --numstat e915490..cf30668` 为完整 18 个文件、全部 `-0` 删行。
2. **前次审查文件未入库**：`REPORT.md:84` 提到前期审查代理 `rev-01` 曾将 `REVIEW.md` 写入工作树且未 `git add`；`cf30668` 合并时未纳入该文件，故仓库 `HEAD` 原无 `WP0.1/REVIEW.md`，本次独立审查已按 Phase 16 规范重新核验并落盘本 `REVIEW.md`。
3. **`validate_schema_against_step` 未隐式调用 `validate()`（API 习惯提示）**：`crates/aether-contracts/src/contract_v3.rs:582-588` 的 `validate_in_memory()` 先调用 `self.validate()?` 再检 `schema.is_none()`；而 `:592-603` 的 `validate_schema_against_step()` 仅核对 `schema` 与 `step_file_schema(step_bytes)`，未自动调 `self.validate()?`。虽然 `:529-531` 的 docstring 已明确提示“需与 `validate()` 成对调用”，未来调用方若单独调用 `validate_schema_against_step()` 仍需自行先调 `validate()`。另 `step_file_schema()`（`:612-627`）为有意识声明的 ASCII 关键字/单引号扫描，非完整 Part 21 词法器。
4. **`BackendKind` / `FallbackRecord` 归属分歧仍存（已在 `REPORT.md` §5.4 如实披露）**：契约 D2 原要求 `BackendKind` 与 `FallbackRecord` 定义在 `aether-contracts`，但仓库实际定义在 `crates/aether-kernel/src/auto_kernel.rs:116,153`。WP0.1 的 `KernelReadOnlyDiagnostics` 用关联类型干净绕开了反向依赖，该结构历史遗留仍可后续视需要统一。

### 4.2 `cf30668 → HEAD (23e8b48)` 的契约与消费者演进

1. **WP0.1 自身交付物在 `HEAD` 保持零偏移**：`crates/aether-contracts/src/contract_v3.rs`、`crates/aether-contracts/tests/contract_v3.rs`、`docs/evidence/waves/WP0.1/*` 及 `docs/evidence/T15.0b_contract.md` 的 `## Contract v3` 节（`HEAD` L274–390）自 `cf30668` 合并以来 **0 次修改**。
2. **后续契约附录严格遵循 WP0.1 的“只增不改”模式**：截至 `HEAD (23e8b48)`，`docs/evidence/T15.0b_contract.md` 先后追加了 **Contract v3.1**（WP-S13，`756dc0a`/`e8a5d23`，§12b 勘误落正文）、**Contract v3.2**（WP-K6，`1e6258c`/`3330e66`，Lead D-017：`rotate_solid`/`scale_solid`/`Transform` 与 `tests/contract_v3_2.rs` 3 个测试）、**Contract v3.3**（WP-K2，`23c4fb5`，Lead D-025/D-026：`WithinBox` 与 `AxisExtreme.top_k = 0`）、**Contract v3.4**（WP-K5，`f1dbb8a`，Lead D-023/D-024/D-031：D15.1 部分圆角 warning、D14 `aether-app` 默认 `occt`、D17 snapshot 接入、D10 六通道接线）以及 **Contract v3.5 / v3.5.1**（WP-K7，`6455d85`/`7fd20b1`/`ad79e1d`，Lead D-033：D18 曲面图元与零轴拒绝）。以上附录均以追加节 + `supersedes` 点名方式演进，未删改 D1–D16 与 v3 正文。
3. **WP0.1 `REPORT.md` §5 所列 3 项后续接线在 `HEAD` 均已落地消费**：
   - D7.7：`crates/aether-kernel/src/selector.rs` 与 `crates/aether-kernel-occt/src/selector.rs` 均已接入 `aether_contracts::{evaluate_edge_parallel, EdgeStraightness}`（WP-K1）；
   - D10：`crates/aether-kernel/src/auto_kernel.rs:1376-1404` 已实现 `impl KernelReadOnlyDiagnostics for AutoKernel`，`crates/aether-mcp/src/tools.rs` 与 `crates/aether-app/src/server.rs` 已通过 `with_analytic_solid` 接入解析通道（WP-K3 / WP-K5）；
   - D17：`crates/aether-contracts/src/lib.rs:465-466` 的 `ConstructiveStepSnapshot` 已按 WP0.1 冻结字段名接入 `#[serde(default)] pub representation_honesty: Option<RepresentationHonesty>`，并在 `aether-kernel` / `aether-mcp` / `aether-assembly` 中消费（WP-K5 等）。

---

## ⑤ 实际执行的核验命令与结果摘要

> 环境：`PATH` 前置 `C:\Users\zsfzr\.cargo\bin`；`TMP=TEMP=G:\newcad\target\tmp`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；`RUST_TEST_THREADS=1`；`CARGO_TARGET_DIR=G:\newcad\target\rev\wp01`（结束后已删除）。

| # | 命令 / 动作 | 关键实测输出摘要 |
|---|---|---|
| 1 | `git -C g:\newcad diff --numstat e915490..cf30668` 与 `0f8e5cc..e9bd294` 比对 | 两者完全一致；18 个文件全部 `-0` 删行；产品 crate 0 改动 |
| 2 | `git -C g:\newcad diff e9bd294..cf30668 -- docs/evidence/T15.0b_contract.md crates/aether-contracts/ docs/evidence/waves/WP0.1/` 与 `cf30668..HEAD` 比对 | `e9bd294..cf30668` 空输出；`cf30668..HEAD` 中 `contract_v3.rs`、`tests/contract_v3.rs`、`docs/evidence/waves/WP0.1/` 均为 0 变更 |
| 3 | Python 逐行比对 `0f8e5cc` / `e915490` / `cf30668` / `HEAD` 的 `T15.0b_contract.md`、测试名与 V3 计划引用 | D1–D16 与旧附录在 `cf30668` 与 `HEAD` 逐字节保留；`contract_v3.rs` 13 个 `#[test]` 与文档/`clause_to_test.md` 13/13 匹配；`clause_to_test.md` §4 的 10 个计划名均真实在 `NEXT_ROUND_PLAN_V3.md` §4，3 个建议名仅在 `FEASIBILITY_AUDIT.md` §C5 |
| 4 | `cargo test -j 1 -p aether-contracts -- --nocapture`（`HEAD = 23e8b48`） | `EXIT=0`；`lib 0` + `tests/contract_v3 13 passed` + `tests/contract_v3_2 3 passed` + `doctests 0`（共 **16 passed / 0 failed**） |
| 5 | `cargo test -j 1 -p aether-contracts --no-default-features`（`HEAD = 23e8b48`） | `EXIT=0`；同上 **16 passed / 0 failed**（`aether-contracts/Cargo.toml` 无 feature 开关） |
| 6 | `cargo fmt -p aether-contracts -- --check` 与 `cargo clippy -j 1 -p aether-contracts --all-targets -- -D warnings` | 两者均 `EXIT=0` |
| 7 | 在 detached worktree `G:\newcad\target\rev\wp01_wt`（`cf30668`）跑 `cargo test -j 1 -p aether-contracts` + 4 次对抗性变异 + SHA256 还原复测 | 变异前 `13/13 PASS`；M1–M4 均精确 `exit=101, 12 passed; 1 failed`（分别命中 4 个目标测试）；还原后 SHA256 一致（`50e835e2…`）且复跑 `13/13 PASS`；worktree 已 `worktree remove` 清理 |
| 8 | 清理 `G:\newcad\target\rev\wp01` 并核对 `git status` | `target\rev\wp01` 已删除；主仓 `crates/aether-contracts/`、`T15.0b_contract.md`、`docs/evidence/waves/WP0.1/` 仅新增本 `REVIEW.md` |
