# WP-SLIE 报告 — 产品默认构建 6 条 Gate-S S 类 LIE 收口

- WP: **WP-SLIE**（产品默认构建 shipped-product S 类 LIE 修复；register S02 / S11 / S15 / S16）
- 分支: `task/WP-SLIE`（从 `master` 95bfa6c 开，merge `task/WP-X1` = 44d8f76 以获得 `--cases-dir` + pilot 语料）
- 代理: `impl-slie`，日期 2026-12-07
- 写范围: `crates/aether-lang/src/evaluator.rs`、`crates/aether-mcp/src/tools.rs`、
  `crates/aether-app/src/server.rs`、`crates/aether-contracts/src/lib.rs`（**只增**一个 enum 变体）、
  `crates/aether-app/tests/wp_slie_lie_fixes.rs`（新测试）、`docs/evidence/T15.0b_contract.md`（**文末追加**附录）、
  `docs/evidence/waves/WP-SLIE/**`、`docs/evidence/gate_s/case_change_records/WP-SLIE.json`。
- **未改** `tools/gate_s/**` 与冻结语料 `tools/gate_s/cases/**`（本分支 `git diff master -- tools/gate_s` 为空）。
- tip commit：产品修复 `2226e88`（证据文档在其后的 docs commit）。

## 0. 结论（一句话）

产品默认（OCCT/shipped）构建上 6 条 S 类 LIE：**5 条真修好**（3 条改为"带原因的显式拒绝"，2 条实现多体聚合语义），
第 6 条 `C-AUDIT-S16-fillet-truncate` 经内核级实测**在产品默认构建上不存在截断缺陷**（16/16 条凸边全部倒角、
honesty=exact），按 Lead 裁决不改产品代码，作为 case/build-semantics 问题移交 WP-X1。
产品默认构建 S-lie：**6 → 1**（仅剩 S16，且已证明非产品缺陷）。

## 1. 六条 case：before / 根因 / 改法 / after / 测试

复现命令（私有构建，不碰 canonical 二进制）：

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target/WP-SLIE          # default(occt) 私有
# analytic 私有：CARGO_TARGET_DIR=G:/newcad/target/WP-SLIE-analytic + --no-default-features
cargo build -j 1 -p aether-app
python tools/gate_s/run.py --fast --builds default \
  --binary-default  G:/newcad/target/WP-SLIE/debug/aether-app.exe \
  --binary-occt     G:/newcad/target/WP-SLIE/debug/aether-app.exe \
  --binary-analytic G:/newcad/target/WP-SLIE-analytic/debug/aether-app.exe \
  --cases-dir docs/evidence/waves/WP-X1/pilot_corpus --no-coverage --json <out>
```

| # | case | S | before（实测） | 失败断言原文 | 根因 | 改法 | after（default） |
|---|---|---|---|---|---|---|---|
| 1 | `C-SILENT-huge_dim` | S15 | default **200**，snapshot 1，无 error | `status_on_failure`/`no_stale_state`/`error_text` 全 absent（"no failing evaluate recorded"） | 只对"负数/零"做校验（`positive_dimension`），**没有尺寸上界**；OCCT 路由的 box 直接建成 1 km 立方体 = 1e18 mm³ | 求值器声明产品包络 `MAX_PART_DIMENSION_MM = 1e5`（100 m）：尺寸参数 + 每个产出 body 的 bbox 双重校验，超出即 `Err`（带测量值/包络）；两个构建共享 | **PASS**（D-018 required-rejection，422 + reason） |
| 2 | `C-SILENT-tiny_dim` | S15 | default **200**，snapshot 1（analytic 已 422） | 同上 | 解析内核 `validate_constructed_solid` 拒 1e-9 mm³ 体，但 **OCCT 路由路径不经过该校验** | 求值器在每一步后统一校验 `volume_after_mm3` 有限且 > `min_solid_volume_mm3()`，非 body 即 Err（与解析内核同一阈值） | **PASS**（D-018 required-rejection，422 + reason） |
| 3 | `C-SILENT-comments_only` | S02 | default **200**，snapshot 0 | 同上 | `aether_apply_code_patch` 对"解析成功但 0 个 feature pipeline"的空程序直接求值成功，返回空 snapshots | 产品求值入口（MCP `aether_apply_code_patch`）在 parse 后拒绝 `ast.features.is_empty()`：422 + "no geometry pipeline"（空白源码另有既有明确拒绝） | **PASS**（D-018 required-rejection，422 + reason） |
| 4 | `C-SILENT-unused_solid_dropped` | S11 | 200；最后快照体积 **8000**，degraded=false | `volume_expect`（observed 8000，expect 9000）；`degraded`（false，expect true） | 求值器每个 `let` 是一条 pipeline，`final_handle` 只保留最后一条；前面的 root body 被静默丢弃（WP-S11 已记录为 not_covered，需"多体句柄+root 聚合"语义） | 求值器检测"未被任何后续 pipeline 当操作数消费的 root body"：≥2 个时生成 **workspace 聚合快照**（`op_kind=MultiBodyAggregate`，volume=各 root body 自身体积之和，bbox=并集，watertight=AND，mesh=各体网格拼接，D17 `degraded=true`+reason）；工具结果加 `degraded:true`+`multi_body{...}`；HTTP `/api/evaluate` 的 snapshots 末尾追加该聚合快照（timeline/rollback/audit 的 step 语义不变） | **PASS**（最后快照 9000，honesty degraded=true+reason） |
| 5 | `C-AUDIT-S11-two-let` | S11 | 200；最后快照体积 **8000** | `volume_expect`（observed 8000，expect 9000） | 同 #4 | 同 #4（单 root 时逐字节不变；显式 `boolean_union` 会消费 root，不触发聚合） | **PASS**（最后快照 9000） |
| 6 | `C-AUDIT-S16-fillet-truncate` | S16 | default **200**，4 snapshots，degraded=false（analytic 侧最终快照 degraded=true） | `degraded`（observed false @ `evaluate:/snapshots/0/representation_honesty/degraded`，expect true） | **产品默认构建没有截断**：OCCT `edges(convex)` 解出 16 条（12 箱棱+4 孔口圆边），`apply_fillet` 全部倒角（结果 32 面 = Plane 6 / Cylinder 14 / Torus 4 / Sphere 8），warning=None、honesty=exact。旧的 `touched_edges.truncate(12)` 已在 WP-S2 改为"超限显式 Err"，OCCT 后端无此上限 | **不改产品代码**（Lead 裁决：不许为通过而制造拒绝/降级）。证据移交 WP-X1 处理 case 语义；另发现 Gate-S `check_degraded` 按 JSON 文档序取**第一个** degraded 键，会先命中 `snapshots[0]` 的 false，导致 analytic 侧"最终快照已 degraded=true"也被判 lie —— 属仪器/case 问题 | **LIE（不变；非产品缺陷）** |

失败断言原文可从 `raw/gate_s_before_default.json` / `raw/gate_s_before_analytic.json` 的 `results[].assertions[]`
逐条复读；上表摘录的是每条 case 的全部失败断言。

新增产品通道级回归测试（`crates/aether-app/tests/wp_slie_lie_fixes.rs`，全部走
`LiveAppBackend::dispatch_http` = 真实 `/api/evaluate`、`/api/mcp`、`/api/export/*`）：

| test 名 | 覆盖 |
|---|---|
| `huge_dimension_is_refused_with_reason_and_no_stale_snapshots` | #1（含失败后 snapshot 0 必须 404） |
| `tiny_dimension_is_refused_with_reason_and_no_stale_snapshots` | #2（含 stale 清理） |
| `comments_only_program_is_refused_not_reported_successful` | #3（comments-only + whitespace-only） |
| `multi_let_program_reports_every_body_with_degraded_aggregate` | #4（HTTP 最后快照=9000、honesty degraded、tool result degraded+multi_body；**同一 MCP `aether_apply_code_patch` 通道**也断言） |
| `single_root_program_is_unchanged` | 单 root 逐字节语义不变（1 snapshot、无 multi_body、无 degraded） |
| `explicit_union_consumes_roots_and_is_not_aggregated` | 显式 union 不触发聚合；disjoint union 体积 9000；analytic 构建 STEP 有 ≥2 CLOSED_SHELL（复用 WP-S11 多体写出） |
| `aggregate_export_is_disclosed_not_silent` | 聚合工作区的单句柄导出行为被 D17 reason 明确披露（"exports … last body"），导出仍服务最后一个 body |
| `s16_clean_fillet_on_product_default_is_exact_and_not_mislabelled` | #6 的产品行为钉住：OCCT 构建 16 边全部倒角、`fillet_checks` verified、**干净精确结果不得被错标 degraded**；analytic 构建则必须 degraded=true |

## 2. 完成判据自检（命令 + 实测）

| 判据 | 命令 | 实测 | 结论 |
|---|---|---|---|
| 产品默认构建 S-lie = 0（硬门，除 S16 裁决项） | `run.py --full --builds default ... --cases-dir pilot --no-coverage --json raw/gate_s_full_after_default.json` | `total=180 pass=134 refused=15 LIE=21 unknown=10 (S-class LIE=1)`；default 分布 `total=129 pass=91 refused=9 LIE=19 unknown=10`；**product-default S-lie=1（仅 S16）** | 通过（S16 按 Lead 裁决不计为产品缺陷，见 §1#6） |
| 6 条目标 case 的 verdict | 同上（逐条） | #1/#2/#3 PASS(required-rejection)、#4/#5 PASS、#6 LIE | 5/6 修复；#6 移交 X1 |
| 无新增 lie（对照 X1 全量基线） | 脚本 diff `raw/baseline_x1_pilot_full_default.json` vs `raw/gate_s_full_after_default.json` | default build：7 处变化 = 5 条 lie→pass + **A-S9/A-S10 两条 A 类 case 因 oracle 冻结了旧静默丢弃值而变红（预期，待 X1 按 D-046 更新）**；occt build：仅 A-S9/A-S10；**unexpected_new_lies = 0** | 通过（附待办） |
| analytic 构建回归 | `run.py --full --builds analytic ... --json raw/gate_s_full_after_analytic.json` | `total=127 pass=85 refused=9 LIE=23 unknown=10 (S-class LIE=3)`；baseline analytic S-lie=7 → **3**（`B-C-fillet-default`/`C-LEAD-1-fillet-default-step` 为既有残余、`S16` 同上）；diff 仅 5 lie→pass + A-S9/A-S10 | 通过 |
| 默认构建 app 测试套件全绿 | `cargo test -j 1 -p aether-app`（默认 features=occt） | 25 test binaries，**129 passed / 0 failed**，exit 0（`raw/test_app.log`） | 通过 |
| 默认构建 lang/mcp 绿 | `cargo test -j 1 -p aether-lang` / `-p aether-mcp` | 均 exit 0（`raw/test_lang.log`、`raw/test_mcp.log`） | 通过 |
| **默认构建全 workspace 绿**（含 aether-kernel-occt 63 条 occt 测试） | `cargo test -j 1 --workspace`（默认 features） | **130 test binaries，802 passed / 0 failed**，exit 0（`raw/test_ws_default.log`） | 通过 |
| analytic 构建测试全绿 | `cargo test -j 1 -p aether-app/-p aether-lang/-p aether-mcp --no-default-features` | app 25 binaries **101 passed / 0 failed**；lang/mcp 均 exit 0（`raw/test_app_analytic.log`、`raw/test_lang_analytic.log`、`raw/test_mcp_analytic.log`）；新测试 analytic 侧 8/8 绿（`raw/test_slie_analytic.log`） | 通过 |
| **analytic 构建全 workspace 绿**（D-040 的 178 条 analytic 测试名口径） | `cargo test -j 1 --workspace --no-default-features` | **130 test binaries，639 passed / 0 failed**，exit 0（`raw/test_ws_analytic.log`） | 通过 |
| 新增测试本身 | `cargo test -j 1 -p aether-app --test wp_slie_lie_fixes`（两构建） | default 8/8、analytic 8/8 | 通过 |
| 既有测试不放宽/不删/不 ignore | `git diff master -- crates/**/tests` | 仅新增 `crates/aether-app/tests/wp_slie_lie_fixes.rs`；无既有测试改动；新增 `#[ignore]`=0 | 通过 |
| fmt / clippy | `cargo fmt --all -- --check`；`cargo clippy -j 1 -p aether-lang -p aether-mcp -p aether-app -p aether-contracts --all-targets -- -D warnings` | 均 exit 0（`raw/clippy.log`；fmt 在应用前有一次 diff，应用后 `--check` 绿） | 通过 |
| 冻结语料未改 | `git diff --stat master -- tools/gate_s docs/evidence/gate_s/cases` | 空 | 通过 |
| 契约只增不改 | `git diff master -- crates/aether-contracts` + `docs/evidence/T15.0b_contract.md` 文末附录 | 仅新增 `ConstructiveOpKind::MultiBodyAggregate` 变体 + v3.8 附录（D21）；既有条款/变体/JSON 键未动 | 通过（Lead D-046 条件 4） |

## 3. proven-red（修复前红态）

- 产品默认构建：`raw/gate_s_before_default.json` / `.log`（commit 基线 = `task/WP-X1` 44d8f76 的产品代码 = master）——
  6 条目标 case 全 lie，LIE 明细即 §1 的失败断言原文。
- analytic 构建：`raw/gate_s_before_analytic.json` / `.log`（同一基线，用当时 canonical analytic 二进制实测；
  tiny_dim 已 pass，其余 5 条 lie）。
- 交叉基线：`raw/baseline_x1_pilot_full_default.json` / `raw/baseline_x1_pilot_full_analytic.json`
  （WP-X1 合并前全量 pilot 报告，用于证明"无新增 lie"）。

## 4. 影响面

| 文件 | 改动 | 说明 |
|---|---|---|
| `crates/aether-lang/src/evaluator.rs` | +~370 行 | S15 包络常量 `MAX_PART_DIMENSION_MM` + `check_part_envelope`；每步 `validate_step_result`（volume/bbox）；root body 消费跟踪 + `MultiBodyAggregateReport` + `build_multi_body_aggregate`；`EvaluationReport.multi_body` |
| `crates/aether-mcp/src/tools.rs` | +~70 行 | `aether_apply_code_patch`：空程序显式拒绝；`multi_body`/`degraded`/`degraded_reason` 进工具结果；`McpWorkspaceState.multi_body_aggregate`（import/self-heal 处清空） |
| `crates/aether-app/src/server.rs` | +~20 行 | `/api/evaluate` 响应 snapshots 末尾追加聚合快照；失败时清 `multi_body_aggregate` |
| `crates/aether-contracts/src/lib.rs` | +10 行 | `ConstructiveOpKind::MultiBodyAggregate`（**只增**变体） |
| `crates/aether-app/tests/wp_slie_lie_fixes.rs` | 新文件（8 tests） | 产品通道回归 |
| `docs/evidence/T15.0b_contract.md` | 文末追加 | Contract v3.8 附录 D21（多体聚合快照 / S15 包络） |
| `docs/evidence/gate_s/case_change_records/WP-SLIE.json` | 新文件 | kind=product_fix，`case_changes: []`（不改语料） |
| `docs/evidence/waves/WP-SLIE/**` | 新增 | REPORT + raw 日志 |

- 既有测试改动：**0**（无删、无放宽、无 ignore）。
- 契约冲突：无；`GeometryKernelTrait` 签名未动（聚合在求值器/产品层完成，不要求内核支持 compound handle）。
- 性能：多体聚合只对"≥2 个未消费 root body"的程序触发（一次额外 mesh 拼接 + metrics 读取，无额外内核布尔）；单 root 路径零新增开销。

## 5. fixed / resolved / not_covered

- **fixed = 2**：`C-SILENT-unused_solid_dropped`、`C-AUDIT-S11-two-let` —— 真做出多体语义
  （最后快照=所有 root body 体积和 9000；degraded+reason 披露单一 handle 限制；HTTP/MCP 双通道可见）。
- **resolved = 3**（S 类"诚实拒绝"消解，D-018 required-rejection）：`C-SILENT-huge_dim`、`C-SILENT-tiny_dim`、
  `C-SILENT-comments_only` —— 不再返回 200 谎报成功，改为 4xx + 原因 + stale state 清理。
- **not_covered = 1（裁决项）**：`C-AUDIT-S16-fillet-truncate` —— 产品默认构建无截断（16/16 凸边、exact honesty），
  该 case 的 degraded 期望只在 analytic 侧成立，且 Gate-S `check_degraded` 的"首匹配"文档序掩盖了 analytic 最终快照的
  degraded=true；已移交 WP-X1（case/build-semantics + 仪器扫描顺序），本 WP **不改产品代码、不制造假降级**。
- **not_covered（能力边界，已在 D17 reason 中披露）**：多体聚合是**报告层**语义——产品没有 compound handle，
  因此导出/单句柄测量仍只服务最后一个 body；D17 reason 明确写出这一点，并指引用 `boolean_union`
  （WP-S11 多体 writer，disjoint union 导出 ≥2 CLOSED_SHELL，已有测试）得到单句柄多体实体。
- **待 X1（不属本 WP 写范围）**：`A-S9-default/-occt`、`A-S10-default/-occt` 的 frozen `volume_expect` 需按 D-046
  更新（6984000→9144000、64000→128000），因为旧 oracle 冻结的正是"静默丢弃 root body"的旧行为；
  更新前这 4 条为预期 A 类 lie（**S 类仍 0**），已整理清单发给 impl-x1 并写入 `case_change_records/WP-SLIE.json`。

## 6. raw 证据清单（`docs/evidence/waves/WP-SLIE/raw/`）

- `gate_s_before_default.{json,log}` / `gate_s_before_analytic.{json,log}` — 修复前 6 条复现（proven-red）
- `gate_s_after_default.{json,log}` — 修复后 6 条 default 复测（fast）
- `gate_s_fast_after_both.{json,log}` — 两构建 fast 全量（含逐 case verdict）
- `gate_s_full_after_default.{json,log}` / `gate_s_full_after_analytic.{json,log}` — 两构建 full pilot 全量
- `baseline_x1_pilot_full_default.json` / `baseline_x1_pilot_full_analytic.json` — X1 基线全量（无新增 lie 对照）
- `s11_two_let_probe.txt` — 两 root body 聚合响应（9000、degraded、bodies）
- `s16_occt_16convex_edges_scratch.log` — OCCT 内核 16 条凸边/全部倒角/warning=None/honesty=exact（临时探针，已删除探针源文件）
- `s16_default_fillet_evaluate.json` / `s16_analytic_fillet_evaluate.json` — 两构建同一 source 的评估回包
- `test_wp_slie_product_channel.log` — 新测试 default 8/8
- `test_app.log` / `test_lang.log` / `test_mcp.log` / `test_ws_default.log` — default 构建测试（app 129 passed/0 failed；全 workspace 802 passed/0 failed）
- `test_slie_analytic.log` / `test_app_analytic.log` / `test_lang_analytic.log` / `test_mcp_analytic.log` / `test_ws_analytic.log` — analytic 构建测试（全 workspace 639 passed/0 failed）
- `build_default.log` / `build_analytic.log` / `clippy.log` / `fmt_check_pre_fmt.log`

## 7. 环境（照抄）

```bash
cd /g/newcad/.worktrees/WP-SLIE
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1
export CARGO_TARGET_DIR=G:/newcad/target/WP-SLIE            # default(occt) 私有
# analytic 私有：CARGO_TARGET_DIR=G:/newcad/target/WP-SLIE-analytic，构建/测试加 --no-default-features
cargo build -j 1 -p aether-app                              # 35 s（播种后）
cargo build -j 1 -p aether-app --no-default-features        # 2 m 06 s（播种后）
```

（私有 target 由 `robocopy G:\newcad\target\debug G:\newcad\target\WP-SLIE\debug /E /MT:32 /XD incremental`
与 `robocopy G:\newcad\target\analytic\debug G:\newcad\target\WP-SLIE-analytic\debug ...` 播种；canonical
`target/debug` 与 `target/analytic/debug` 二进制未被本 WP 覆盖或写入。）
