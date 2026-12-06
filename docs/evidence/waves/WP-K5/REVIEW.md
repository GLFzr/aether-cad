# WP-K5 独立审查报告（OCCT 默认化 + 6 通道，M17/M18）

> 审查者：独立审查代理（无项目历史记忆，仅以仓库证据 + 复跑 + 破坏性验证为据）
> 日期：2026-12-06｜对象：`task/WP-K5`（worktree `G:/newcad/.worktrees/WP-K5`）
> 被审 tip：`bf89ef3`（merge master `3bc575f`）；master 当前 `3bc575f`；分支 base `20354e0`
> 环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K5`、`OCCT_ROOT=…/occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`cargo -j 1`（与报告一致）
> 红线遵守：**未改任何代码/测试、未提交**；破坏性验证全部用临时编辑并在验证后 `git checkout` 还原（终态 `git status` 干净、HEAD `bf89ef3`）。

---

## 1. 判定

**有条件通过（PASS with conditions）**。三条判据全部复跑为绿，破坏性验证三条全部可按预期变红；未发现"改测试变绿/放宽断言/删测试/伪造字节"的证据；默认特征确实是承重根因（去掉即红）。但有两个**不属于本包代码缺陷、却必须在下一波门禁前处理**的阻塞项（B1 构建口径、B2 门禁稳定性），以及 1 个由本包接线新暴露的产品层诚实性缺口（H1，影响 S09 关闭判定）和若干证据/契约文字不准。

- **阻塞项：2**（B1：Gate-S/测试门禁的"两构建"语义已被默认化破坏，`tools/lead_gate/gates.sh:65` 不改则冻结语料静默改测 OCCT；B2：OCCT 并发 flake 现在会打中**默认**门禁，本机实测 occt 门禁 2 跑 1 崩、`auto_kernel` 测试二进制 10 跑 4 崩，属既有 flake 但被 M18 放大）。
- **高（影响 S09 关闭，不阻塞合并本包）：1**（H1：`aether_trigger_self_healing_loop` 在默认构建下对"部分可行圆角"反复报 `Applied 1 self-healing patch(es)` 却什么都没修——D-023 把 warning 接进 snapshot 后新暴露的 no-op 成功；REPORT §5.5"产品级自愈仍不可达"的结论与实测相反）。
- **中：4**（M1 报告 4 处数字与实测不符；M2 ledger 7 行 evidence 仍写"52 added"；M3 契约 v3.4 附录点名的 2 个测试不存在；M4 gate_s 证据的 repo_head 是中间提交）。
- **低：4**（L1 "逐字节"实为 CRLF→LF 归一；L2 Gate-S 草案 9 vs 实际 10 条；L3 D-024 说"v3.3 附录"而实际写 v3.4 未说明 v3.3 已被 WP-K2 占用；L4 WARN 文案 "requested 20.00mm but auto-degraded to 20.00mm" 自相矛盾式表述）。

一句话：**核心声明（①默认构建 fillet STEP=MANIFOLD 真走 OCCT；②OCCT 模式下六通道对 analytic-owned 句柄真实可用；③402→486、disappeared=0、changed=8 均有 ledger）经独立复跑全部成立**；问题集中在门禁口径/文档精度/新暴露的下游行为。

---

## 2. 分项结论

### 2.1 默认化根因与真实性（判据①）

**结论：根因正确，不是"解析内核也恰好 MANIFOLD"的巧合。**

- 根因接线：`crates/aether-app/Cargo.toml:22 default = ["occt"]`、`:23 occt = ["aether-kernel/occt","aether-mcp/occt","aether-lang/occt"]`；内核 `crates/aether-kernel/Cargo.toml:17 occt = ["dep:aether-kernel-occt"]` 且 `crates/aether-kernel/src/lib.rs:1-2` 仅在该 feature 下编译 `auto_kernel`；MCP 侧 `crates/aether-mcp/src/tools.rs:60 pub type WorkspaceKernel = AutoKernel`（无 feature 时 `:58` = `HybridGeometryKernel`）、`:93` 工作区内核即 `WorkspaceKernel::new()`；产品入口 `crates/aether-app/src/server.rs:11-21 LiveAppBackend` 包的就是 `AetherMcpServer`。整条链成立。
- **破坏性证明**（见 §4-①）：同一测试用变更前默认特征集 `--no-default-features` 构建，`default_build_manifold_step_for_fillet` 在 `crates/aether-app/tests/wp_k5_default_occt.rs:104` 变红，快照实测 `FACETED_BREP + degraded:true + 弦差 0.152 mm`；该构建的 STEP 不可能是 MANIFOLD。即"默认 feature"是承重变量。
- 二进制面证据：默认构建 `aether-app.exe` 29,308,416 B，二进制内含 `Open CASCADE`/`cadrum`/`TKTopAlgo`/`TKernel` 字符串；`--no-default-features` 构建 8,415,232 B，上述字符串 0 次。默认构建确实编译/链接了 OCCT。
- 判据①测试本身强度足够：既断言 `snapshots[1].representation_honesty.representation == MANIFOLD_SOLID_BREP && degraded == false`，又断言 STEP 文本含 `MANIFOLD_SOLID_BREP`+`ADVANCED_FACE` 且不含 `FACETED_BREP`（`wp_k5_default_occt.rs:104-135`）；实测 STEP 29,998 B。

### 2.2 六通道真实性（判据②，产品入口实测，不是只看测试）

**结论：六个通道在默认（OCCT）构建下对 analytic-owned 句柄真实可用，不是"空壳有字节"。** 我起真实产品进程（`aether-app --serve 7911`，默认构建）用 HTTP/JSON-RPC 逐通道取值：

| 通道 | 实测（产品入口） | 真实性判据 |
|---|---|---|
| IGES | 200，2349 B，29 行**全部 80 列**，`T0000001` 终止记录存在，DE 实体 **Type-190 ×12**（盒 6 平面×2 条 DE） | 结构可解析、实体数与几何一致 |
| HLR SVG | 200 `image/svg+xml`，2901 B，**24 个 `<line>`**（盒 12 边×3 视图） | 有真实投影线段，不是空 `<svg/>` |
| HLR DXF | 200，2493 B，`ENTITIES`，**24 个 LINE**、3 个 SECTION | 同上；圆柱夹具 HLR 实测 246 LINE + 1 CIRCLE |
| 平面剖切 | `supported:true`，**1 contour / 8 点**，area **8000.000 mm²**，perimeter **360.000 mm**（100×80 盒 z=25） | 面积/周长与解析闭式完全一致 |
| G0–G2 连续性 | `supported:true`，`pairs_evaluated=12`，每对含 `edge_id/face_a/face_b/g0_mm/g1_deg/g2_per_mm` 实测值（盒 12 棱 90°） | 逐对真实计算，不是范围占位 |
| 曲率/斑马 | `supported:true`，盒 6 个面 `surface_kind=Plane`、面积 4000/8000 与几何一致；**圆柱夹具**第 3 面 `Cylinder`、`principal_curvature_max_per_mm=0.05`（=1/20 mm，精确） | 非平凡值正确，排除"恒 0"空壳 |
| SDF 晶格 | `supported:true`，1683 顶点 / **4036 三角形**，envelope bbox 非空 | 有真实网格 |

OCCT-owned 句柄（含真圆角最终体）实测：`POST /api/export/igs` → **501** + 明确 reason（"owned by the OCCT backend … has no analytic representation … D10 v3 invariant 3 / D9 one-way"），`aether_render_section_cut` → `supported:false` + 同类 reason。与契约 v3.4 D10 第 2 条、D10 v3 不变式 3、D9 单向桥一致，**没有**用网格切片/重解析冒充。

### 2.3 D-023 接线与"五字段进产品出口"

**结论：AutoKernel 确实不再丢 warning；五字段出现在 HTTP 产品出口；MCP 侧不返回原始 snapshot（既有设计），仅以审计告警形式体现。**

- 丢 warning 的三个点已修：`auto_kernel.rs:659-720`（OCCT-owned base / analytic→OCCT 桥成功 / 解析自愈三条路径全部 `let (result, warning)` 并 `record_feature_warning`）；`warnings: Mutex<HashMap<u64,…>>`（`:229`，私有、不新增公有访问器，D10 不变式 4 合规）；`evaluator.rs:250-262`（带外通道）+ `:1148`（`apply_fillet` 臂不再 `let (h, _)`）。
- **产品入口实测**（默认构建，`POST /api/evaluate`，100×80×50 盒 + ⌀10 通孔，`fillet(edges(convex), r=20)`）：fillet 步快照返回
  `representation=MANIFOLD_SOLID_BREP, degraded=true, degraded_reason="requested 20 mm, applied 20 mm … 2 of 14 selected edge(s) skipped (ids [2,3]) … max safe 9.761 mm…"`，
  同时 `healing_warning=Some{requested 20, fallback 20, offending_edge_ids [2,3], suggested_code_patch "fillet(radius=9.76mm)"}`。这正是 D15.1（v3.4）/D17 规则 1 要求的"成功但降级"。
- 下游产品出口：`aether_audit_geometry_health` 返回 `WARN_FILLET_DEGRADED`（reason 含请求/实测值与跳过边），说明 warning 已真正流到 S09 的产品审计层，而不是停在库层。
- 边界：MCP 工具（如 `aether_apply_code_patch`）只返回 `step_count/health_issues/...`，**不返回**原始快照数组，因此"五字段出现在 MCP 原始出口"这句不成立（快照是 HTTP `/api/evaluate` 的产品出口；MCP 侧是审计派生字段）。这是既有设计，非本包造假，但报告措辞应写明。

### 2.4 契约 v3.4 附录（D-024）与 D15.1 更正

- **只增不改：成立**。`git diff --numstat 3bc575f...HEAD -- docs/evidence/T15.0b_contract.md` = `115 0`（0 删除）；v3.4 附录从 `T15.0b_contract.md:568` 起，D1–D17 与 v3/v3.1/v3.2/v3.3 正文无删改。
- **D15.1 更正准确**：原文 D15 决策 1 确实写 `OcctKernel::apply_fillet` 成功返回 `(handle, None)`（`T15.0b_contract.md:222`），v3.4 附录点名 supersede 它（`:590/:595-617`），与 Lead D-024 的追认（`LEAD_DECISIONS.md:113-116`：接受偏离、要求"成功且无降级=None；部分成功必须带 warning/degraded"）逐条对得上，且给出"fallback=实际施加半径（本情形=请求半径）"这一容易误读点的明确定义。
- **偏差**：附录 `:590` 点名验证测试 `partial_fillet_snapshot_is_degraded_in_snapshot`、`:592` 点名 `clean_fillet_snapshot_is_exact_brep` —— 这两个名字在仓库中**不存在**（实际为 `wp_k5_degradation_wiring.rs:242 partial_fillet_carries_a_degradation_warning` 与 `:218 occt_wiring::clean_fillet_snapshot_is_exact_brep_honesty`）。契约是冻结物，"验证测试"列写幽灵名字属契约级错误（见问题 M3）。

### 2.5 重基线合法性（判据③）

**结论：合法。`disappeared=0` 属实，8 条变化逐条理由成立（是"行为被默认 occt 改变"，不是"为了绿而改"）。**

- 名字集独立复算：`pre=402`（与 `docs/evidence/waves/W3/test_names_default.now` 内容一致，仅 CRLF→LF，见 L1）、`post=486`、`disappeared=0`、`added=84`；W0 frozen default 241 名 100% 在 post，W0 frozen occt 188 名 100% 在本次 occt 名单。我用当前 HEAD 现场 `cargo test --workspace -- --list` 得到 **486 唯一名，与 `raw/post_change_test_names_default.txt` 逐名一致（diff 为空）**。
- `changed=8` = 1 条根变更（Cargo default）+ 1 条期望值变更（`export_igs_empty_payload_is_error`：501→200+DE，**加强**）+ 7 条去 `cfg(not(occt))` 闸（`gold_11`、`server::tests::{rollback_out_of_range_is_error, test_dispatch_17_real_tools_structure, test_former_stub_tools_compute_real_geometry_when_inputs_exist, test_loft_nurbs_continuity_and_curvature_are_real}`、`tools::tests::{iges_entity_written, iges_refuses_unwritable_solids_instead_of_shipping_an_empty_payload}`）。逐条看 diff：**断言体与期望值逐字节未改，只有 `#[cfg]`/注释变化**；合法性对应契约 v3.4 D14 第 3 条允许项 (b)"501 不可用 → 可用"。
- 84 个 added 的记账可核：9 新测试（3+5+1，文件内可数）、44 个原本 `cfg(feature="occt")` 的测试进入新默认套件、31 个由 merge master 带入（我用 `git diff 20354e0..3bc575f` 的新增 `fn` 集合核对：31 个全部命中 master 侧，0 个由 WP-K5 提交引入）。其中 44 里 43 个也出现在 pre-occt 名单、1 个（`tools::tests::step_product_name_is_part_name_on_an_occt_written_step`）只在新默认套件出现，因为旧的 occt 门禁命令 `-p aether-app -p aether-kernel -p aether-kernel-occt` 不列 aether-mcp 的 lib 单测——记账口径可解释，不是漏项。
- **no delete / no skip / no relax**：`git diff --diff-filter=D` 无文件删除；新增 `#[ignore]`/skip 0 条；无容差常量改动；`wp_s1` 的 IGES 空载荷控制（(ii-b) 用仍为空的 `/api/export/dxf`）保留。
- 判据③测试的**局限**（不构成作弊，但需知道）：`wp_k5_baseline_ledger.rs` 的 `changed` 集合来自 manifest 自报（`:153-177`），只能证明"声明的变化都有 ledger + 没有名字消失 + 新增都记账"，**不能发现"名字不变但行为/期望被悄悄改写"**。本审对 8 条逐条人工 diff 后未发现该类问题；但这类审计永远需要人工过一遍 diff，脚本不能替代。

### 2.6 构建口径陷阱（重点，**已证实**）

**结论：报告 §5.1 的说法成立，且比它写的更严重——不只是 Gate-S 的二进制口径，整个"两构建"纪律都已塌缩。**

1. **W2 Gate-S "default" 二进制确实是 OCCT 构建（硬证据）**：`docs/evidence/gate_s/report_w2_fast.json` 的 `binaries.default` = 27,243,008 B、sha `fae6145…`，而提交 `7d0ed2d`（该报告 `tested_source_commit`）的 `crates/aether-app/Cargo.toml` **没有** `default = ["occt"]`。我直接扫该快照文件 `target/gate_s_bin/run_20261206-025249/aether-app-default.exe`：含 `Open CASCADE`×14、`cadrum`×32、`TKTopAlgo`/`TKernel`；同 run 的 `aether-app-occt.exe` 字节数**完全相同**（27,243,008），两者只有内嵌路径导致的 sha 不同。对照真正的解析构建（`target/k5-analytic/debug/aether-app.exe`，8,415,232 B）上述字符串 0 次。其 `C-AUDIT-M18-default-build` 在该二进制上判 PASS（observed MANIFOLD）——在"默认=解析"的世界里不可能，证明 W2 baseline 的 default 列被 OCCT 二进制污染。**该 baseline 不能作为"lie_count 不增加"的对照**（报告结论正确）。
2. **必须改的不止一行**：`tools/lead_gate/gates.sh:65` 的 default 二进制须改 `--no-default-features`；但同样要处理 `gates.sh:36` 默认套件与 `:43` occt 套件——**M18 之后两者已是同一 feature 配置**：默认 workspace 构建经 feature 统一把 `aether-kernel/occt`、`aether-mcp/occt`、`aether-lang/occt` 全打开（实测：默认门禁里 `aether-kernel/tests/wp_k5_degradation_wiring` 跑的是 5 条含 `occt_wiring` 的版本；`wp_k5_default_occt` 的 3 条全在）。因此"默认 490 / occt 315"不再代表两个构建，只有 315 是 490 的子集重跑，**真正的解析构建从测试门禁里消失了**（报告说"库 crate 单元测试仍钉解析后端"只在单 crate 跑时成立，在 workspace 门禁里不成立）。
3. 要求（Lead/gate-fix，非本包权限）：`gates.sh:65` 加 `--no-default-features`；并补一门解析配置测试（如 `cargo test -p aether-kernel -p aether-mcp -p aether-lang` 的默认跑，或 `cargo test --workspace --no-default-features` 的等价物）；`tools/gate_s/run.py:127-128` 提示文本同步。`case_change_record_wp_k5.json` 的 `build_procedure_change` 已给出 patch 草案（正确方向）。
4. 副作用（报告未写）：M18 后**任何干净环境 `cargo build -p aether-app` 都需要 OCCT 资产**（`OCCT_ROOT` 或联网下载 37 MiB）；CI/ubuntu（WP-I4、M23）未验证。这是默认化必然付的代价，需在门禁环境固化。

### 2.7 M17 剩余的 501 与 D9/D10（一致性）

`AutoKernel::with_analytic_solid` 对 `BackendRef::Occt(_) => None` 且**不执行闭包**（`auto_kernel.rs:1280`），调用方据此显式 501/`supported:false`（`tools.rs:486/509`）。实测默认构建：真圆角最终体 IGES=501+reason、section=`supported:false`+reason。与 D10 v3 不变式 3、D9 单向桥完全一致；**没有**"为了六通道全绿而给 OCCT-owned 句柄造解析体"。M17 记为 partial（analytic-owned 可用 / OCCT-owned 诚实拒绝）是准确的口径。

### 2.8 性能（默认 occt 后常用路径）

混合结果，**没有系统性变慢**：

- 产品进程实测（默认构建、cache miss 冷路径）：盒 `/api/evaluate` **0.8–0.9 ms**（解析 fast path 保留）；OCCT 圆角 evaluate **~28 ms**、该件 STEP 导出 **~14 ms**。
- 重模型：`s02b_bracket_nochamfer` 353 ms vs 门禁 A/B 里解析 6 ms（差值是 OCCT 首次调用的一次性初始化 ~0.29 s）；`s03_cast`（大量圆角）**3.30 s vs 解析 0.46 s（约 7×）**；`s16_plate33`（大量布尔）**5.01 s vs 解析 21.9 s（约 4× 快）**。即"圆角类变慢、布尔类变快、轻模型只付一次性 init"，需如实告知用户。

### 2.9 write-scope 扩张（自认 3 处，逐条判）

1. `crates/aether-contracts/src/lib.rs:461` 加 `#[serde(default)] representation_honesty` + 5 个外 crate 机械补 `None`：**必需**。D17 正文（`:372`）冻结该接入点、D-023 明确要求 K5 把 warning/degraded 进 snapshot；不加字段 D-023 无法完成。机械补全 7 处字面量是编译必需。**追认通过**（但契约文件属于硬红线，需 Lead 正式追认，报告已标出）。
2. `aether-lang/src/evaluator.rs:250-262,1148`：**必需**，D-023 点名的 `let (h, _)` 丢弃点，最小改动。
3. `tests/wp_d1_mass_properties.rs` 迭代器化：**必需**，默认化后该段代码才进入 clippy `--all-targets` 视野，`needless_range_loop` 会打挂 `-D warnings`；断言逐字节等价（我核过 diff）。
   另有 `aether-kernel/src/tessellator.rs`、`aether-kernel-occt/src/mesh.rs`（§4.3 scope 行未列）——D-023/D17 必需，REPORT §4.1 已列但 §5.3 未列入"扩张"，建议 Lead 追认时一并确认。

---

## 3. 判据复跑表（本审实测）

| # | 判据/门 | 命令（本 worktree） | 实测 | 结论 |
|---|---|---|---|---|
| 1 | `default_build_manifold_step_for_fillet` | `cargo test -j 1 -p aether-app --test wp_k5_default_occt` | **3 passed / 0 failed**（0.13 s）；STEP 29,998 B，`MANIFOLD_SOLID_BREP`+`ADVANCED_FACE`，无 `FACETED_BREP`；snapshot `degraded=false` | **PASS** |
| 2 | `six_channels_available_in_occt_mode` | 同上 | **PASS**；打印 IGES 2349 B / SVG 2901 B / area 8000 mm² / 12 pair / 6 face / SDF 4036 tris（注：报告写 1470 B/931 B，见 M1） | **PASS** |
| 3 | `baseline_changes_ledger_complete` | `cargo test -j 1 -p aether-app --test wp_k5_baseline_ledger` + `python docs/evidence/waves/WP-K5/verify_baseline_ledger.py` | 1 passed；脚本 `PASS … pre=402 post=486 disappeared=0 changed=8 wp_k5_ledger_rows=9`（exit 0） | **PASS** |
| 4 | 默认套件 | `cargo test -j 1 --workspace` | **490 passed / 0 failed**，两次运行（200 s 含构建、107 s）均绿；`-- --list` 唯一名 **486**，与 `raw/post_change_test_names_default.txt` 逐名一致 | **PASS** |
| 5 | occt 套件 | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt` | 第 1 跑：**崩**（`auto_kernel.exe` `exit code 0xc0000005 STATUS_ACCESS_VIOLATION`，104 passed 后）；第 2 跑：**315 passed / 0 failed**（91 s）；`--list` 315 行/312 唯一名（3 个跨 binary 重名） | **PASS（可 flaky，见 B2）** |
| 6 | 格式 | `cargo fmt --all -- --check` | exit 0 | **PASS** |
| 7 | 名字台账 | 与 W0 frozen 比对 | default 241/241 在、occt 188/188 在；MISSING_DEFAULT=0、MISSING_OCCT=0 | **PASS** |
| 8 | clippy | （未跑，见 §6） | — | 未验证 |
| 9 | 产品入口六通道 | 真实进程 `--serve 7911` + HTTP/JSON-RPC 探针 | 见 §2.2，全部真实值 | **PASS** |
| 10 | D-023 产品出口 | 同上，部分可行圆角夹具 | 五字段 + warning + `WARN_FILLET_DEGRADED` 全出现 | **PASS** |

---

## 4. 破坏性验证记录

| # | 破坏方式 | 预期 | 实测 | 还原 |
|---|---|---|---|---|
| ① | 用**变更前默认特征集** `cargo test -p aether-app --no-default-features --test wp_k5_default_occt`（等价"把默认 feature 去掉 occt"；因 `--no-default-features` 与"旧默认"是同一构建配置，且不动仓库） | 判据①红 | **红**：exit 101，`wp_k5_default_occt.rs:104` panic，observed `FACETED_BREP`、`degraded:true`、reason 含 `0.152 mm` 弦差 | 无需还原（未改文件） |
| ② | 在 `tools.rs` 临时把 IGES 通道改回"unavailable→501"（模拟变更前通道代码） | 判据②红 | **红**：exit 101，`wp_k5_default_occt.rs:170` panic，`left: 501 / right: 200`，error 文本为注入的 501 reason | `git checkout -- crates/aether-mcp/src/tools.rs`；重跑 **3 passed** |
| ③ | 从 `docs/evidence/baseline_changes/ledger.jsonl` 删除 1 行（`export_igs_empty_payload_is_error` 那行） | 判据③红 | **红**：exit 101，`wp_k5_baseline_ledger.rs:164` panic，`changed test export_igs_empty_payload_is_error has no WP-K5 ledger row naming it` | `git checkout -- ledger.jsonl`；重跑 **1 passed** |
| ④ | 二进制口径复核：对 W2 报告"default"快照做字符串扫描；对当前两构建二进制做同样扫描 | 验证 §2.6 | W2 default 与 W2 occt **字节数相同**且都含 OCCT 字符串；真解析构建 0 次 OCCT 字符串、8.4 MB | 只读 |

终态核验：`git status --porcelain` 空、`HEAD=bf89ef3`、工作树与破前一致。

---

## 5. 问题清单

### 阻塞（Lead/gate-fix 动作，非本包代码缺陷）

- **B1｜两构建口径已塌缩**（§2.6）。`tools/lead_gate/gates.sh:65`（default 二进制）与 `:36/:43`（两套测试门禁）在 M18 后不再是两个构建；解析配置从测试门禁中消失。后果：Gate-S `build:"default"` 冻结语料静默改测 OCCT（违反 FREEZE §4），且未来"默认套件"不能证明解析后端行为。修法：`:65` 加 `--no-default-features`；补一门解析配置测试门禁；同步 `tools/gate_s/run.py:127-128` 提示。报告已自报此点但仍低估了测试门禁部分。
- **B2｜OCCT 并发 flake 进入默认门禁**（既有问题，被 M18 放大）。现象：`aether-kernel/tests` 的 `auto_kernel` 二进制（`#![cfg(feature="occt")]`，15 用例并行共享 OCCT）实测 **10 跑 4 崩**（`0xc0000005`，2 次发生在全部用例 OK 之后的进程退出阶段），`--test-threads=1` 6 跑 6 绿；occt 门禁 2 跑 1 崩（崩在 104 passed）。既有证据：`docs/evidence/waves/WP-D1/REPORT.md:119` 已登记同类 flake、`docs/evidence/T5.5.log:135-139` 记录 OCCT 不可双线程并用。M18 之前它只影响 occt 门禁；现在默认门禁同样中招（本次 2/2 通过属运气/负载差异）。建议：门禁加 `RUST_TEST_THREADS=1`，或给受影响的测试二进制加文件内锁（如 `occt_mcp_smoke.rs` 的 `OCCT_SMOKE_LOCK` 先例），否则 Lead 门禁会随机红。

### 高（影响 S09/诚实性关闭判定）

- **H1｜D-023 接线新暴露：自愈循环把 no-op 当成功**。产品入口实测（默认构建，部分可行圆角 r=20、跳过边 [2,3]）：连续两次 `aether_trigger_self_healing_loop` 都返回 `patches_applied:1`、`patched_source` 只把 `radius = 20.0mm` 改成 `20.000mm`，`aether_audit_geometry_health` 仍报 `WARN_FILLET_DEGRADED`。根因：`crates/aether-mcp/src/self_healing.rs:20-28` 无条件用 `warn.fallback_value_mm` 重写 radius，而 OCCT 部分可行的 `fallback_value_mm == requested`（D15.1 明确"本情形下等于请求半径"），warning 自带的 `suggested_code_patch`（选小半径/拆选择器）被忽略。M18 前 occt 模式 warning 被丢（loop 0 补丁），解析自愈的 fallback<requested（补丁有效），所以此 no-op 成功路径是**本包接线后新可达**。与报告 §5.5（`REPORT.md:137-138`）"产品级自愈仍不可达"的结论直接矛盾（实测可达且会误报修复）。建议：单独开 follow-up（或本包加一条判据/修复）：`fallback == requested` 时不得宣称修复；改用 `suggested_code_patch`/报告"无法自动自愈，请改选择器"。**在修好前不要对外宣称 S09 已完全关闭。**

### 中

- **M1｜REPORT 数字与实测不符（4 处）**：`REPORT.md:66` 写 "IGES 1470 B / HLR SVG 931 B"（实测 2349 B / 2901 B，测试自身 nocapture 也打印 2349/2901）；`:67` 写 "post=455"（实测 486）；`:125` 建议 docs_gate 更新为 "default=459 / occt=315"（实测唯一名 486/312、原始行数 486/315；459 来源不明）；`:59/:122` 写 Gate-S 草案 "9 条"（`gate_s_cases_draft.json` 实为 **10** 条：1 M18 + 7 通道 + 2 拒绝）。证据文件本身可复现，是报告文字陈旧/笔误，须勘误后再作为 Lead 依据。
- **M2｜ledger 7 行 evidence 陈旧**：`docs/evidence/baseline_changes/ledger.jsonl:21-27` 均写 "0 disappeared, 52 added"；最终 manifest/实测为 added=84（`baseline_manifest.json` counts：84）。不影响合法性，但 ledger 是审计物，数字应更新。
- **M3｜契约附录点名 2 个不存在的测试**：`docs/evidence/T15.0b_contract.md:590` 的 `partial_fillet_snapshot_is_degraded_in_snapshot`、`:592` 的 `clean_fillet_snapshot_is_exact_brep` 在仓库中不存在（真实名见 §2.4）。契约是冻结物，"验证测试"列必须真实可跑；建议在 v3.4 附录内加一条勘误（只增）或由 Lead 授权修正。
- **M4｜Gate-S 证据的源提交是中间提交**：`docs/evidence/waves/WP-K5/raw/gate_s_fast_pinned_builds.json` 的 `repo_head/tested_source_commit = 67224f2`（master 的 WP-S9 提交，非本分支 tip `bf89ef3` 之前的分支态），且 `repo_dirty:false` 描述的是主 worktree 而非供测二进制。M18 的 A/B 观测（解析=LIE / OCCT=PASS）仍成立（与源码无关的构建配置事实），但"lie/pass 计数"不是最终 tip 的；报告引用时应写明提交与二进制 sha 的对应关系（二进制 sha 已记录，可追溯）。

### 低

- **L1｜"逐字节"不成立**：`REPORT.md:49` 称 pre 名单"原样/逐字节"拷入，实测 `raw/pre_change_test_names_default.txt` 为 LF、`docs/evidence/waves/W3/test_names_default.now` 为 CRLF（内容逐名相同，归一后 `cmp` 相等）。建议改称"按行归一后逐名一致"。
- **L2｜Gate-S 草案条数**：见 M1（9 vs 10）。
- **L3｜D-024 说 v3.3、实际写 v3.4**：`T15.0b_contract.md:576-577` 引 D-024"后续以 Contract v3.3 附录更正 D15"；实际标题为 v3.4（`:568`）。原因应是 v3.3 已被 WP-K2/D-025 占用（`:490`），但附录未写这一句，读者会以为版本号写错。建议补一句说明。
- **L4｜WARN 文案自相矛盾式表述**：`crates/aether-mcp/src/introspection.rs:342` "Fillet '…' requested 20.00mm but auto-degraded to 20.00mm"（部分可行时 fallback==requested）。逻辑不假（降级在选择集，reason 有说明），但读起来像"降级到同一个数"，建议改为"选择集降级"措辞。
- **L5｜tiny**：默认 workspace 运行 passed=490 与唯一名 486 的差异是 4 个跨 binary 重名（如实披露即可）；`--list` 口径报告对 default 用唯一名、对 occt 用原始行数（315 vs 312），建议统一。

---

## 6. 未验证处（本审未做/做不了）

1. **clippy**：`cargo clippy -j 2 --workspace --all-targets -- -D warnings` 未复跑（全量 clippy 重编译成本高，且报告称由 Lead 门认证；wp_d1 的 lint 修复我核过 diff 等价）。**若 Lead 门禁要以此包合并，请务必自己跑一次 clippy**。
2. **Gate-S 正式重基线**：我未跑 `tools/gate_s/run.py`（属 Lead 职责、且需要先修 B1 的构建口径），因此"lie_count 不增加"本审**无法给出合法结论**（W2 baseline 已证实被污染）。`report_w2_fast.json` 的结论我只验证了"default 二进制是 OCCT"这一点。
3. **干净环境/CI**：M18 后默认构建需要 OCCT 资产（`OCCT_ROOT` 或联网下载）未验证；Linux/ubuntu（M23/WP-I4）未验证。
4. **flake 率**：B2 的 4/10 是在本机当前负载下测得，随机器/并发变化；未做更大样本统计，也未定位到具体失败用例（`read_step_returns_the_backend_that_actually_parsed_it` 曾在一次崩溃前报 FAILED，细节随进程崩溃丢失）。
5. **DSL 层面 product-level 自愈的其它路径**（chamfer/shell 无 warning 通道）未逐条验证；只验证了 fillet 的部分可行场景。
6. **OCCT-owned 句柄六通道的"真算法"**（D10/D9 边界内的 HLR/IGES/曲率/连续性）本包明确不做，我未评价其可行性；只确认 501 行为符合契约。
7. 报告 §2 的 proven-red 日志（`raw/proven_red_default_build_manifold.log`）来自**测试文件的早期修订**（当时 3 条用例都未加 cfg 闸，日志显示 3 tests），与最终文件（`--no-default-features` 下 1 test）不完全对应；失败断言相同，我已用最终文件复现同样红（§4-①）。属证据版本备注，不改结论。
8. `docs/evidence/waves/WP-K5/gate_s_cases_draft.json` 的 10 条只做了格式/断言词表核对（`model.py` 支持 `mcp` op 与 `channel_available/mcp_supported`），未在 Gate-S 仪器里实跑。
