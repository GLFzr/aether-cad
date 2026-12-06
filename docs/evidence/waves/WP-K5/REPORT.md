# WP-K5 报告 — OCCT 默认化 + 6 通道（M17/M18）

> 分支：`task/WP-K5`（base `20354e0`，已 `git merge master`）｜worktree：`.worktrees/WP-K5`｜私有 target：`G:/newcad/target/wt/WP-K5`
> 本包承接：V3 §4.3 WP-K5（M17/M18）＋ **D-023**（OCCT warning 进 snapshot）＋ **D-024**（Contract v3.4 附录更正 D15）＋ D-027 提的"自愈目标半径 vs WP-K4 预检估计一致性"复核。

## 1. 做了什么（逐条对应 §4 的动作编号）

### 1.1 默认化（动作 1，register M18）
- `crates/aether-app/Cargo.toml`：`[features] default = ["occt"]`。产品默认构建 = OCCT-aware `AutoKernel`；`--no-default-features` 仍得纯解析构建（**显式**、非默认）。库 crate（`aether-kernel`/`aether-lang`/`aether-mcp`）**不改**默认，仍 occt opt-in，其单元测试继续钉解析后端。
- `AutoKernel` 运行时选路本已由 D16 实现（K1–K4 落地），本包**不重写路由**：只补"谁开启 feature"这一缺失接线。解析精确特例（盒/柱/拉伸/旋转/扫掠/放样/布尔/选择器）仍走解析后端；真圆角/倒角/抽壳/惯量/水密代理/STEP 导出权威仍归 OCCT（D16 20 行矩阵一字未改）。
- 契约记录：`docs/evidence/T15.0b_contract.md` **Contract v3.4 附录** §"D14（v3.4 产品级修订，M18）"（只增不改）。

### 1.2 六通道在 OCCT 模式打通（动作 2，register M17）
- `crates/aether-mcp/src/tools.rs`：新增 `active_analytic_solid()`（两构建统一实现）+ `analytic_solid_unavailable()`；
  - 解析构建：直接读 `HybridGeometryKernel` 句柄表；
  - **OCCT 模式**：经契约 v3 的 `KernelReadOnlyDiagnostics::with_analytic_solid(handle, f)`（D10 澄清，WP-K3 已实现）在闭包内取 `&BRepSolid` 并**拷贝**（D10 v3 不变式 2 明确允许"纯计算/拷贝"）。
- 六个通道（7 个交付点）由"OCCT 模式一律 501"改为"analytic-owned 句柄返回真实结果"：
  | # | 通道 | MCP 工具 / HTTP | OCCT 模式证据（`six_channels_available_in_occt_mode`） |
  |---|---|---|---|
  | 1 | IGES | `/api/export/igs` | 200，非空 IGES（含 `T0000001` 终止记录、Type-190 平面） |
  | 2 | HLR SVG | `/api/export/hlr_svg` | 200 `image/svg+xml`，含 `<svg` |
  | 3 | HLR DXF | `/api/export/hlr_dxf` | 200，含 `ENTITIES` |
  | 4 | 平面剖切 | `aether_render_section_cut` | supported，1 个 contour，area = 8000 mm²（100×80 盒 z=25） |
  | 5 | G0–G2 连续性 | `aether_evaluate_surface_continuity` | supported，12 个 face pair |
  | 6 | 曲率（数值+斑马数据） | `aether_render_zebra_and_curvature` | supported，6 个 analytic face |
  | 7 | SDF 晶格 | `aether_optimize_topology_sdf` | supported，三角形数 > 0 |
- **诚实另一半**：OCCT-owned 句柄（例如 fillet 之后的最终体）**仍然显式 501 + 原因**（D10 v3 不变式 3：OCCT 句柄没有解析表示；D9 桥单向），由 `occt_owned_handle_channel_refusal_is_explicit` 钉住；**不得**用网格切片/重解析 STEP 冒充。
- 契约记录：v3.4 附录 §"D10（v3.4 接线，M17）"。

### 1.3 D-023 接线（动作 3）：OCCT warning / degraded / accuracy 进 snapshot（D17）
- `crates/aether-kernel/src/auto_kernel.rs`
  - 新增私有 `warnings: Mutex<HashMap<u64, SelfHealingWarningContract>>`（**不是**公有访问器，不违反 D10 不变式 4）；
  - `apply_fillet_impl` 两条返回路径（OCCT-owned base、analytic base 过桥）不再 `let (result, _warning)`：warning 原样返回并记账；
  - `export_snapshot`：对 OCCT 句柄把 `healing_warning` 填进快照，并写 `representation_honesty`：干净成功 = `MANIFOLD_SOLID_BREP` + `degraded:false`；有 warning = `degraded:true` + reason 含 `requested/applied` 实测值（D17 规则 1）。
- `crates/aether-contracts/src/lib.rs`：`ConstructiveStepSnapshot` 增加 `#[serde(default)] pub representation_honesty: Option<RepresentationHonesty>`（字段名 `SNAPSHOT_HONESTY_FIELD`，D17 冻结接入点），并机械补齐全部快照字面量初始化（见 §4 影响面）。
- `crates/aether-kernel/src/tessellator.rs`（解析后端）：快照填 D17 五字段——`exact_brep = Some` → `ANALYTIC_EXACT`/`degraded:false`；`None` → `FACETED_BREP`/`degraded:true` + 弦差 0.05 mm；self-healing fillet 的 `FilletReport.honesty`（WP-S2 已产出但停在库层）随快照带出。
- `crates/aether-kernel-occt/src/mesh.rs`：OCCT 快照默认 `MANIFOLD_SOLID_BREP` + `EXACT`。
- `crates/aether-lang/src/evaluator.rs`：`execute_call_on_kernel` 增带外 warning 通道，`apply_fillet` 臂不再 `let (h, _)` 丢弃；快照缺省时补写。
- 结论：**"部分可行圆角"（K4 预检剔除部分边）在快照里是"成功但降级"**（`degraded:true` + 跳过边），不再与干净成功不可区分（S09 的产品层缺口由 D-023 指定由本包关闭）。

### 1.4 D-024：Contract v3.4 附录更正 D15（动作 4）
- `docs/evidence/T15.0b_contract.md` 文末追加 **Contract v3.4 附录**（+115 行，**只增不改**，D1–D17 与 v3/v3.1/v3.2/v3.3 正文一字未删）：
  1. **D15.1 更正**：干净成功 `None`；**部分成功必须 `Some(warning)`**（reason 含 `degraded`、跳过边、请求/实际值），无一条边可行才是 `Err`；
  2. **D14 产品级修订**（M18）；
  3. **D17 接入记录**（五字段 snapshot，D-023）；
  4. **D10 接线记录**（六通道 `with_analytic_solid` 口径 + OCCT-owned 仍 501）。

### 1.5 重基线 + ledger（动作 5）
- 预置基线：把 Lead 在 base commit `20354e0` 的 Gate 产物 `docs/evidence/waves/W3/test_names_{default,occt}.now` **原样**拷入 `docs/evidence/waves/WP-K5/raw/`（pre-change 402 个默认测试名，逐字节证据）。
- 变更面（含 `git merge master` 后的最终 tip）：`pre=402 → post=564`；**disappeared = 0**（既有测试名一个不少，W0 frozen 241 名全部在 post 中）；added = 162 = 44 个原本 occt-only 的测试在新默认构建中出现 + 10 个本包新测试 + **108 个由合并进分支的其它 WP（WP-D3/S9/I1/I3/I6 等）新增的测试**（已在 `baseline_manifest.json` 的 `additions_from_other_merged_wps` 记账，与本包无关、无需 ledger 行）。
- 变化测试共 **8 条**，逐条进 `docs/evidence/baseline_changes/ledger.jsonl`（**+9 行**，`wp = "WP-K5"`）：
  - 1 行 = 根变更（`crates/aether-app/Cargo.toml` 的 `[features].default`）；
  - 1 行 = 期望值变更 `export_igs_empty_payload_is_error`（occt 分支 501 → 200+真字节，**加强**断言、容差未放宽）；
  - 7 行 = 7 个既有测试去掉 `cfg(not(feature="occt"))` 构建闸（`gold_11_live_http_ipc_and_exact_step_export`、`server::tests::rollback_out_of_range_is_error`、`server::tests::test_dispatch_17_real_tools_structure`、`server::tests::test_former_stub_tools_compute_real_geometry_when_inputs_exist`、`server::tests::test_loft_nurbs_continuity_and_curvature_are_real`、`tools::tests::iges_entity_written`、`tools::tests::iges_refuses_unwritable_solids_instead_of_shipping_an_empty_payload`）——断言体与期望值逐字节未改，只是重新在产品默认构建里运行。
- 机器核对：`baseline_changes_ledger_complete`（Rust 测试，`crates/aether-app/tests/wp_k5_baseline_ledger.rs`）+ 独立脚本 `docs/evidence/waves/WP-K5/verify_baseline_ledger.py`；审计台账 `docs/evidence/waves/WP-K5/baseline_manifest.json`。

### 1.6 新增判据 + Gate-S 草案（动作 6）
- 新测试：`crates/aether-app/tests/wp_k5_default_occt.rs`（3 条判据）、`crates/aether-kernel/tests/wp_k5_degradation_wiring.rs`（5 条 D-023/D17）、`crates/aether-app/tests/wp_k5_baseline_ledger.rs`（1 条 ledger 判据）。
- Gate-S：**本包未改 `tools/gate_s/**`**（冻结）。草案 `docs/evidence/waves/WP-K5/gate_s_cases_draft.json`（10 条只增用例：1 条 M18 + 7 条六通道 + 2 条 OCCT-owned 拒绝）已由 gate-fix 并入 `tools/gate_s/cases/wp_k5_channels.json`（10/10 PASS，见 §5.1 最终 tip 实测）；构建口径修正由 Gate-S v3 三构建语义解决（见 §5.1）。

### 1.7 follow-up（独立审查 H1）：自愈循环的 no-op 不得报 `Applied`
- **问题（H1，高危）**：`SelfHealingOrchestrator::apply_healing_patches` 把"rewriter 返回 `Ok`"当"应用了一个补丁"。WP-K4 的**部分可行圆角** warning 满足 `fallback_value_mm == requested_value_mm`（没缩径，降级在**选择集**）；循环把 `radius = 20.0mm` 重写成 `radius = 20.000mm`（同一数值，仅字面格式变化），报 `patches_applied: 1` / "Applied 1 patch(es)"，而审计仍报 `WARN_FILLET_DEGRADED`、几何完全没变 —— 新的"成功但没变"LIE。
- **修法**（`crates/aether-mcp/src/self_healing.rs`）：新增 `apply_healing_patches_report()`，逐 warning 判断
  1. **数值 no-op**：`|fallback - requested| <= max(1e-9 mm, |requested|·1e-9)` → 不重写、记入 `noop_patches`（带 reason 与跳过边号）；
  2. **文本 no-op**：rewriter 输出与当前源字节相同 → 记 no-op；
  3. 其余才真正重写并计入 `applied`。
  `crates/aether-mcp/src/tools.rs` 的工具臂：`applied > 0` 才重新求值；`applied == 0 && noop_patches 非空` → **`tool_unsupported`（`supported:false` / `status:"unsupported"`）**，reason 写明"changed nothing … reduced selection, not a reduced radius"并给替代操作；payload 增加 `noop_patches` / `warnings_before` / `warnings_after` 三个诚实字段。旧的 `apply_healing_patches` 保留为兼容包装。
- **判据**：`self_healing_noop_is_not_reported_as_applied`（`crates/aether-mcp/tests/wp_k5_self_healing_noop.rs`，`#![cfg(feature = "occt")]`）——夹具 = 100×80×50 盒 + ⌀10 通孔 + `fillet(target = edges(convex), radius = 20mm)`（12 条外棱可行、2 圈孔口棱 9.8mm 上限被跳过），断言：不报 applied、`supported:false`、源不被改写、warning 仍在、二次运行同样 no-op。
- **回归**：真实缩径自愈路径不变——`gold_04_ai_spatial_mistake_and_self_healing_loop` 仍绿（该夹具走 "OCCT 预检整体 Err → 解析回退自愈 20→7.84"，fallback≠requested，正常 applied 并清 warning）。

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | **`default_build_manifold_step_for_fillet`** 绿：默认构建下圆角件 STEP 为真 `MANIFOLD_SOLID_BREP`/`ADVANCED_FACE`，不是 `FACETED_BREP` | PASS：STEP 含 `MANIFOLD_SOLID_BREP`（1）+ `ADVANCED_FACE`（19），不含 `FACETED_BREP`；快照 `representation_honesty.representation = MANIFOLD_SOLID_BREP`, `degraded=false` | `cargo test -j 1 -p aether-app --test wp_k5_default_occt` → `3 passed; 0 failed`（`raw/default_gate_after.log` 全量也绿） | 通过 |
| 2 | **`six_channels_available_in_occt_mode`** 绿：六通道在 occt 模式返回可用结果，不再是 501 | PASS：IGES 2349 B / HLR SVG 2901 B / HLR DXF 有 `ENTITIES` / section area 8000 mm² / 12 continuity pair / 6 curvature face / SDF 4036 triangles（本 follow-up 实测，见 `raw/after_fix_six_channels.log`） | 同上；并用 `occt_owned_handle_channel_refusal_is_explicit` 钉住 OCCT-owned 仍是显式 501 | 通过 |
| 3 | **`baseline_changes_ledger_complete`** 绿：每个变化测试都有 ledger 行 | PASS：`pre=402 post=564 disappeared=0 changed=8 wp_k5_ledger_rows=9`（post 随 H1 follow-up 与合并进分支的其它 WP 增长，均已在 manifest 记账） | `cargo test -j 1 -p aether-app --test wp_k5_baseline_ledger` → 1 passed；`python docs/evidence/waves/WP-K5/verify_baseline_ledger.py` → `PASS …`（exit 0） | 通过 |
| 4 | 三条都有 **proven-red** | 4 次红跑：判据 1（`--no-default-features` = 变更前默认构建）exit 101；判据 2（tools.rs 回退到 `20354e0`）exit 101；判据 3a（删光 WP-K5 ledger 行）exit 101；判据 3b（只删那 1 条重基线行）exit 101 | 见 `proven_red.json` + `raw/proven_red_*.log` | 通过 |
| 5 | **默认套件** `cargo test -j 1 --workspace` 全绿 | **568 passed / 0 failed**（exit 0；最终 tip，`-- --list` 原始 568 / 去重 564） | `raw/default_gate_after.log` | 通过 |
| 6 | **occt 套件** `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt` 全绿 | **327 passed / 0 failed**（exit 0；`-- --list` 原始 327 / 去重 322） | `raw/occt_gate_after.log` | 通过 |
| 7 | 既有测试名一个不少（除非重基线且有 ledger） | pre 402 → post 564，**消失 0**；W0 frozen 241 名 100% 在场；8 条变化测试均有 ledger 行 | 判据 3 的脚本同时核对 frozen 名单 | 通过 |
| 9 | **H1 判据**：自愈循环 no-op 不得报 Applied | PASS：`patches_applied` 缺失（不是 1）、`supported:false`/`status:"unsupported"`、reason 含 reduced selection、源未改写、二次调用同 no-op | `cargo test -j 1 -p aether-mcp --features occt --test wp_k5_self_healing_noop` → 1 passed（红→绿见 §3） | 通过 |
| 8 | 格式/静态（Lead 门） | `cargo fmt --all -- --check` exit 0；`cargo clippy -j 2 --workspace --all-targets -- -D warnings` exit 0（修了 `wp_d1_mass_properties.rs` 2 处因默认 occt 才被编译的既有 lint，语义不变） | `raw/` 无独立日志（Lead 复跑） | 通过 |

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

> 详见 `docs/evidence/waves/WP-K5/proven_red.json`；base commit `20354e0`。

| 判据 | 修复前条件 | 用例 | exit | 输出摘要 |
|---|---|---|---|---|
| 1 | 同一 commit 用**变更前默认 feature 集**（`--no-default-features`）构建 | `default_build_manifold_step_for_fillet` | 101 | 快照 `representation: FACETED_BREP`（`degraded:true`，reason 含实测弦差 0.152 mm）；断言 `left: FACETED_BREP != right: MANIFOLD_SOLID_BREP` |
| 2 | `tools.rs` 回退到 `20354e0`（变更前通道代码），其余为分支 tip | `six_channels_available_in_occt_mode` | 101 | `{"error":"IGES export requires the analytic B-Rep; the OCCT-mode workspace kernel (AutoKernel) exposes geometry only through GeometryKernelTrait (contract D10)","export":"igs"}` |
| 3a | 删光 9 条 WP-K5 ledger 行 | `baseline_changes_ledger_complete` | 101 | `there must be at least one WP-K5 ledger row (the default-feature switch itself)` |
| 3b | 只删 1 条（重基线测试那条） | `baseline_changes_ledger_complete` | 101 | `changed test export_igs_empty_payload_is_error has no WP-K5 ledger row naming it (baseline_changes_ledger_incomplete)` |
| H1 | 修复前 `self_healing.rs` + 旧工具臂（review H1 前的分支 tip） | `self_healing_noop_is_not_reported_as_applied` | 101 | `Applied 1 self-healing patch(es).` / `patches_applied: 1` / `patched_source` 仅把 `radius = 20.000mm` 改写（数值仍 20.0），warning 未消除 |

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

### 4.1 改动文件（20 个 tracked + 4 个新文件 + 证据目录）
| 文件 | 改动 | 理由 |
|---|---|---|
| `crates/aether-app/Cargo.toml` | `default=["occt"]` + 注释 | 动作 1 / M18 |
| `crates/aether-kernel/src/auto_kernel.rs` | +109/−（warnings 表、warning 透传、snapshot honesty、D17 填值） | 动作 3 / D-023 |
| `crates/aether-kernel/src/tessellator.rs` | 快照 honesty（解析侧） | D-023/D17 |
| `crates/aether-kernel-occt/src/mesh.rs` | 快照 honesty（OCCT 侧默认 MANIFOLD） | D-023/D17 |
| `crates/aether-lang/src/evaluator.rs` | warning 带外通道（不再 `let (h, _)`） | D-023（D-023 点名 evaluator.rs:997） |
| `crates/aether-mcp/src/tools.rs` | 六通道统一走 `with_analytic_solid`；~320 行（含去 cfg、删旧拒绝构造器、IGES/HLR 通道合并） | 动作 2 / M17 |
| `crates/aether-mcp/src/server.rs` | 测试 helper 去 occt 闸 + `representation_honesty` 快照字面量 | 动作 5/6 |
| **`crates/aether-contracts/src/lib.rs`** | 快照结构 +`representation_honesty` 字段（`#[serde(default)]`）**＋ 全部字面量初始化补齐** | D-023 要求"五字段进 snapshot"；D17 冻结接入点（`SNAPSHOT_HONESTY_FIELD`）。**这是声明 write scope 之外的最小改动，需 Lead 复核**（见 §5.3） |
| `crates/aether-assembly/src/{dfm,fea_lite}.rs`、`crates/aether-render/src/{headless_vlm,visual_diff}.rs` | 各 +1 行 `representation_honesty: None`（机械） | 同上：结构体字面量必须补齐字段；**无语义变化** |
| `crates/aether-app/tests/wp_s1_status_honesty.rs` | occt 分支期望 501 → 200+DE 记录（**加强**） | 动作 2/5；ledger 行 2 |
| `crates/aether-app/tests/golden_cad_benchmarks.rs` | 去掉 `gold_11` 的 `cfg(not(occt))` | 动作 5；ledger 行 3 |
| `crates/aether-mcp/src/{server,tools}.rs`（测试部分） | 7 个测试去 `cfg(not(occt))`（含 helper 去闸） | 动作 5；ledger 行 4–9 |
| `crates/aether-app/tests/wp_d1_mass_properties.rs` | 1 个 `needless_range_loop` 迭代器化（断言不变） | 该段代码原本被 occt 闸挡在默认 clippy 之外，默认化后才被检查到；仅 lint 修复 |
| `docs/evidence/T15.0b_contract.md` | +115 行 **v3.4 附录**（只增不改） | 动作 4 / D-024 |
| `docs/evidence/baseline_changes/ledger.jsonl` | +9 行 | 动作 5 |
| 新：`crates/aether-app/tests/wp_k5_default_occt.rs`、`crates/aether-app/tests/wp_k5_baseline_ledger.rs`、`crates/aether-kernel/tests/wp_k5_degradation_wiring.rs`、`docs/evidence/waves/WP-K5/**` | 新测试 + 证据 | 动作 3/6 |

### 4.2 既有测试处理（逐条理由见 ledger）
- **期望值变更 1 条**：`export_igs_empty_payload_is_error`（501 → 200+DE；M17 修复后 IGES 真可用，且断言**变强**）。
- **去构建闸 7 条**：断言不变，因 M17 让它们在 OCCT 模式可用而恢复在默认构建运行（覆盖不减反增）。
- **不删、不 skip、不放宽容差**：`git diff` 中无 `#[ignore]`、无容差常量改动；`wp_s1` 的 `sheet-metal` 空载荷控制、proven-red 断言全部保留。

### 4.3 契约
- 未改契约**正文**；仅 `T15.0b_contract.md` 追加 **Contract v3.4 附录**（D-024 授权 + M17/M18 记录）。`crates/aether-contracts` 的代码改动是 D-023 指名的 D17 接入点（结构体字段），已在 §5.3 标明需 Lead 复核。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

### 5.1 Gate-S 构建口径与重基线（已由 Lead/gate-fix 解决，本包只留证据）
- **问题（WP-K5 引入）**：WP-K5 之后 `cargo build -p aether-app` 就是 OCCT 构建；若 Gate-S 仍用该命令产出 `default` 二进制，所有 `build:"default"` 冻结用例会静默改测 OCCT 内核，等于用构建口径重基线冻结语料（违反 FREEZE §4）。
- **已解决**：gate-fix/Lead 在 Gate-S v3 采用**三构建**语义（`tools/gate_s/run.py` / `driver.py`）：`analytic` = 纯解析构建（`--no-default-features`，private `CARGO_TARGET_DIR=target/analytic`）、`default`/`occt` = 产品 OCCT 构建；`build:"both"` 展开为 `analytic+default`。这同时实现了本包 `case_change_record_wp_k5.json` 里 `build_procedure_change` 的建议（"default 必须 pin 到 --no-default-features"），且把 analytic 单列为独立构建标签更清晰。**本包无需再改**。
- **发现（保留）**：仓库旧基线 `report_w2_fast.json` 的 "default" 二进制字节数 27,243,008 / sha `fae6145…`，且其 `C-AUDIT-M18-default-build` 判 PASS（MANIFOLD）——在"默认=解析后端"的旧世界里不可能，说明 W2 的 default 二进制实际是 OCCT 构建（共享 target 目录被覆盖）。**该基线不能作为 "lie_count 不增加" 的合法对照**；正式重基线需 Lead 在 `20354e0` 或合并后的 anchor 上用 v3 三构建重测。
- **最终 tip 实测（本次 follow-up，`repo_head = tested_source_commit = 1205c23`）**：`python tools/gate_s/run.py --fast --builds analytic,default,occt --binary-analytic <analytic> --binary-default <occt> --binary-occt <occt> ...` →
  `total=157 pass=114 refused=8 LIE=25 unknown=10 (S-class LIE=9)`；
  分构建：`default: total=6 pass=6 LIE=0`、`occt: total=45 pass=41 refused=4 LIE=0`、`analytic: total=106 pass=67 LIE=25`。
  **本包 10 条 WP-K5 用例全部 PASS**（M18 默认构建真 B-Rep 1 条 + 六通道 7 条 + OCCT-owned 显式拒绝 2 条），OCCT 构建 **0 LIE**。证据：`raw/gate_s_fast_final.json` / `raw/gate_s_fast_final.log`（repo_head 见文件内 `repo_head`/`tested_source_commit` 字段）。
- **用例草案已并入**：gate-fix 已把本包草案按语料限制并入 `tools/gate_s/cases/wp_k5_channels.json`（commit `c8d1e3f`，10 条，上一条实测即跑该文件）。`docs/evidence/waves/WP-K5/gate_s_cases_draft.json` 保留为原始草案记录。

### 5.2 文档数字（docs_gate 单一数据源）
- 本次默认套件与 occt 套件的实测数（最终 tip）：`cargo test --workspace -- --list` = **568**（运行 passed = 568；去重后 564）；`-p aether-app -p aether-kernel -p aether-kernel-occt --features occt -- --list` = **327**（运行 passed = 327；去重后 322）。`docs/evidence/docs_gate/test_counts.json`（D-019：Lead 维护的唯一数字源）需由 Lead 按 `--list` 原始行数更新为 **default=568 / occt=327**（上一轮已按早期数字 486/315 更新；D-019 规定该文件由 Lead 更新，本包未改）。W0 frozen 名台账不受影响（100% 在场、0 丢失）。

### 5.3 需要 Lead 追认的 write-scope 扩张（3 处，均已最小化）
1. `crates/aether-contracts/src/lib.rs`：`ConstructiveStepSnapshot` 加 D17 字段（D-023 要求"五字段进 snapshot"；D17 正文冻结了该字段名并把接入点留给后续 WP）。连带 5 个外 crate 的**纯机械** `representation_honesty: None`（assembly×2、render×2、contracts mock）。若 Lead 不接受，D-023 只能停在 warning 层（不满足"D17 五字段"）。
2. `crates/aether-lang/src/evaluator.rs`：D-023 点名的 warning 丢弃点，最小改动（带外通道 + 快照补写）。
3. `crates/aether-app/tests/wp_d1_mass_properties.rs`：2 处 clippy lint 修复（默认化后才进入 clippy 视野；纯 lint、断言不变）。

### 5.4 六通道的边界（不是缺陷，是契约事实）
- 仅对 **analytic-owned** 句柄可用；**OCCT-owned** 句柄仍 501（D10 v3 不变式 3 + D9 单向桥）。典型含真圆角的最终体是 OCCT-owned，因此其 HLR/IGES 仍不可用——要根治需 OCCT 侧 HLR/IGES 算法（属 WP-D4/D5 或 OCCT FFI 扩展），本包在 v3.4 附录 D10 段写明口径，并加了显式拒绝测试，不做近似。
- 曲率/连续性只在解析/NURBS 面可算；OCCT-owned 体不提供（同上）。
- M17 状态应记为 **部分解决**：从"OCCT 模式六通道全缺"→"analytic-owned 全可用 + OCCT-owned 诚实 501"。M18 完全解决（默认构建即真 B-Rep）。

### 5.5 D-027 复核结论（自愈目标半径 vs WP-K4 预检）
- **follow-up 订正（原结论"产品级自愈仍不可达"是错的）**：解析自愈路径在产品级**可达**。`AutoKernel` 的 OCCT-first 圆角在 OCCT 返回 `Err` 时会按 D15.2/D16 #11 回退解析自愈；而 WP-K4 预检的"**整体**不可行"本身就是 `Err`（例如 100×80×8 板 r=20：估计上限 `0.98×8 ≈ 7.84 mm` < 20，全部边不可行 → 预检 `Err` → 解析回退把 20 缩到 ≈7.8 并带 warning）。既有 `gold_04_ai_spatial_mistake_and_self_healing_loop` 一直是这条路径的实测（本包全量默认套件里仍绿）。因此自愈循环的诚实性必须真修而不是宣称"不可达"——H1 修复见 §1.7。D15.2 的内核通道与"warning 进快照"（`analytic_self_healed_fillet_snapshot_keeps_the_warning`）都在本包覆盖。

### 5.6 未覆盖 / 不做
- 不放宽任何容差；不删任何测试；未改 `tools/gate_s/**`；未提交 master（只提交 `task/WP-K5`）。
- 六通道在 OCCT-owned 句柄上的真算法（HLR/IGES/曲率/连续性）未做（见 §5.4）。
- Gate-S 的正式重基线（需 §5.1 修正后由 Lead 在 base commit 重测）未做——属 Lead 门禁职责。

## 6. fixed / resolved / not_covered（V3 §1 报数规则）

| 指标 | 数 | 说明 |
|---|---|---|
| **fixed** | **6 / 6** 本包认领项 | ①默认化（M18）②六通道接线（M17 的 capability 半边）③D-023 接线 ④D-024 v3.4 附录 ⑤重基线 ledger ⑥**review H1**：自愈循环 no-op 不再报 Applied（红→绿，含 `self_healing_noop_is_not_reported_as_applied`；3/3 原判据 + 1 条 H1 判据绿 + 2 套门禁绿） |
| **resolved** | **M18 完全；M17 部分** | M18：默认构建出真 B-Rep（判据 1 + Gate-S 冻结用例 A/B）。M17：OCCT 模式六通道对 analytic-owned 句柄可用、OCCT-owned 诚实拒绝（判据 2）；"两构建能力互斥"不再是全局事实 |
| **not_covered** | 3 项 | ①OCCT-owned 句柄的六通道真算法（D10/D9 契约边界）②Gate-S 正式重基线（Lead 职责，见 §5.1）③产品级自愈可达性（D-027，见 §5.5） |
