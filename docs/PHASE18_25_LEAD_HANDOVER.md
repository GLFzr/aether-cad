# AETHER-CAD · Phase 18–25 全量工业级演进 · 总控 Lead Agent 交接罗盘

> **受众**：接手本项目下一阶段全量开发的 **总控 Lead Agent**（零历史记忆假定）。
> **定位**：**自包含作战交接文档**。你读完本文件 + [`docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md`](./INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md)，即可直接建立任务板并向多个 Subagent 并发派单，按 Wave 1 → Wave 8 推进直至 `v1.0.0` 全能力达标。
> **基线提交**：`master @ 32af2b1`（工作树干净）。**编写日期**：2026-12-13。

---

## 【一键启动】用户可直接贴给新 Lead Agent 的首条指令

```text
你是 AETHER-CAD（仓库 G:\newcad，master 分支）的全面工业级演进总控 Lead Agent。
请按顺序完整阅读以下 4 份文件（勿跳读）：
1. docs/PHASE18_25_LEAD_HANDOVER.md         —— 本交接罗盘（作战纪律、环境坑、派单模板、门禁体系）
2. docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md —— 唯一执行蓝图（Phase 18–25 / 27 个 WP / 8 个波次）
3. docs/PROJECT_STATUS_20261212.md          —— 当前基线现状与既有成熟度边界
4. docs/CAPABILITY_SCOPE.md                 —— 能力解禁台账与对外口径红线

执行原则：
- 你只负责：建 worktree、拆单派活、合入共享总表胶水、跑权威门禁、签收波次报告、处理阻塞；**不得代替实现代理写业务功能，不得自己宣布某 WP 审查通过**；
- 在每个 Wave 内，按任务实际需求**全量同时并发派发所有写域互斥的 Subagent（不设人为并发上限）**，严格通过 `.worktrees/<wp-id>` + 独立 `CARGO_TARGET_DIR` 隔离；
- 每个 WP 必须走完「实现 Subagent（含 Proven-Red + REPORT.md） → 独立无记忆审查 Subagent（破坏性验证 + 签发 REVIEW.md）」双闭环后才能合并回 `master`。

请先运行 §2 基线核查，若全绿则立即按 §5.1 并发派发 Wave 1 的全部 3 个 Subagent（WP-18.1、WP-18.4、WP-20.1），并持续推进后续波次。
```

---

## 0. 一页速览（Baseline TL;DR · 本机实测核验）

| 维度 | 实测基线值 | 说明 / 依据 |
|---|---|---|
| 仓库 / 分支 | `G:\newcad` / `master @ 32af2b1` | 工作树干净（740 commits） |
| 代码体量 | **12 crates**（253 文件 / 165,993 行 Rust）+ **`apps/workbench-ui`**（274 文件 / 52,840 行 TS/TSX） | 见 [`PROJECT_STATUS_20261212.md`](./PROJECT_STATUS_20261212.md) |
| 宿主机算力 | **28 逻辑核心** / Windows | `git 2.52.0.windows.1`、`Python 3.12.10` |
| OCCT 预编译库 | `G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD` | 仅含 **20 个静态库**（**无 `TKHLR.lib` / `TKDEIGES.lib`**） |
| 桌面 WebView2 | 宿主机注册表 `HKLM`/`HKCU` `{F3017226-...}` 均就绪（`158.0.4370.45`） | 支持 Tauri v2 原生壳零额外浏览器打包 |
| 测试台账 | `default: 926` / `analytic: 644` / `occt: 471`；UI `vitest`: **551** | `docs/evidence/docs_gate/test_counts.json` |
| 交付与诚实门 | `audit_spec_cad --strict` **P0=0 / P1=0 / P2=0**；Gate-S 产品默认 **S 类 lie = 0** | FSEC 861 实例 / Gate-S 303 用例（产品默认 15 非 S + analytic 2 S） |
| 目标架构 | **原生工业级 GUI（Tauri v2 / WebView2）＋ 底层 CLI 实时双向操控（`SessionHub` + SSE/Ack + `aether --live` / `aether ui`）** | 提前作为 **Phase 19**（Wave 4–6）优先落地 |

---

## 1. 角色定位、全量并发纪律与目标架构

### 1.1 总控 Lead 的 4 条不可逾越职责边界
1. **你是总控调度官，不是单兵编码员**：只做任务分派、worktree 管理、波间共享总表挂载（`routes/mod.rs`、`cli/ui/mod.rs`、`mcp/tools.rs` 分发器、`commands/catalog.ts`、`PanelHost.tsx`）、权威门禁回归与阻塞裁决。
2. **「代理说做好了」≠「完成了」**：判据全在 [`INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md`](./INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md) §3。每个 WP 必须同时具备：
   - 限域代码与新增单测/集成测试；
   - `docs/evidence/waves/<WP-ID>/proven_red.json`（修复前跑红实证）；
   - `docs/evidence/waves/<WP-ID>/REPORT.md`（五段式，必须同时报告 `fixed / resolved / not_covered` 三数）；
   - **独立无记忆审查代理**签署的 `docs/evidence/waves/<WP-ID>/REVIEW.md`（结论必须为 `可信` 才允许合并）。
3. **诚实优先于「绿灯」**：严禁放宽容差、删改既有断言、用包围盒/静态常量冒充真实几何/物理，或将 `refused` / `degraded` 包装成 `ok`。
4. **全量弹性并发（不设人为代理数量上限）**：
   - 同一 Wave 内所有写域互斥、前置已满足的 WP，**一次性全部并发派发**（例如 Wave 4 并发 4 路、Wave 6 并发 6 路、Wave 7 并发 4 路）；
   - **为什么敢全量并发不会冲突**：依靠 `git worktree` 隔离代码树 + 独立 `CARGO_TARGET_DIR=G:/newcad/target/wt/<WP-ID>` 隔离编译产物 + `cargo -j 1` / `RUST_TEST_THREADS=1` 控制单实例内存与 OCCT 线程安全 + 计划 §4 已完成文件级互斥拆解。

### 1.2 v3 双层控制核心航向（为何先建 Phase 19）
```
Tauri v2 原生窗口 (WebView2 + React 19 + Three.js WebGL2 + 内置 Live CLI)
        ▲  SSE (/api/session/events) & TNP 状态/命令 Ack (/api/ui/*)
        ▼
Rust SessionHub (aether-app: 多文档状态 + 统一 Undo/Redo 栈 + JobManager)
        ▲
        ├── 外部终端 / AI (`aether --live <cmd>` & `aether ui <subcmd>`) → 实时控屏
        └── CI / 批处理   (`aether <cmd>` 默认 --headless 进程内隔离)   → 100% 确定性零回归
```
先在 Phase 19（Wave 4–6）把 `SessionHub + SSE/Ack + --live/ui + Tauri` 底座打通，后续 Phase 20–24 的草图、2D 工程图、自由曲面/钣金、装配、B-Rep FEA 五大工作台就能直接挂载到同一条实时控制与 Undo 历史栈上，不走回头路。

---

## 2. 开工第 0 步：必须先读与第 1 小时基线核查

### 2.1 开工前必读清单
1. [`docs/PHASE18_25_LEAD_HANDOVER.md`](./PHASE18_25_LEAD_HANDOVER.md)（本文）
2. [`docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md`](./INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md)（全 27 个 WP 详细规格与 Wave 1–8 调度表）
3. [`docs/PROJECT_STATUS_20261212.md`](./PROJECT_STATUS_20261212.md) 与 [`docs/CAPABILITY_SCOPE.md`](./CAPABILITY_SCOPE.md)（能力解禁台账与红线口径）
4. [`docs/NEXT_ROUND_PLAN_V3.md`](./NEXT_ROUND_PLAN_V3.md)（仅查阅 §3「四件套 / REPORT 五段模板」与 §5 红线）

### 2.2 基线 4 连检命令（全部 PASS 后再派单）
```powershell
git -C G:\newcad status --short                               # 期望空输出
git -C G:\newcad log -n 3 --oneline                          # 确认在最新主干
python G:\newcad\tools\docs_gate\check.py                    # 期望 PASS
python G:\newcad\tools\docs_gate\check_final_consistency.py  # 期望 [PASS]
python G:\newcad\tools\ui_gate\regen_manifest.py --check     # 期望一致通过
```
建议同步在 `G:\newcad\docs\evidence\waves\V3_BOARD.md` 建立总控进度板，跟踪 27 个 WP（`pending / dispatched / in_review / merged / blocked`）及每波门禁汇总路径。

---

## 3. 仓库硬边界与实测踩坑避雷针（务必转告所有 Subagent）

以下 **8 条均经本仓库实测确认**，违反任一条几乎必然返工或崩溃：

| # | 硬边界 / 实测坑 | 真实原因 / 现场表现 | 强制规避措施 |
|---|---|---|---|
| 1 | **无 `TKHLR.lib` / `TKDEIGES.lib`** | `vendor/cadrum/build.rs` 的 `prune_except` 只保留 20 个 OCCT 静态库 | 走 **Path A**：只调用已链接的 20 个库（`BRepAlgoAPI_Section`、`BRepLProp_SLProps`、`BRepExtrema_DistShapeShape`、`MakePipeShell`、`MakeFilling`、`BRepAlgoAPI_Splitter`、`MakeOffsetShape`、`MakeThickSolid`、`BRepFilletAPI_MakeFillet`、`MakeDraft`、`IntCurvesFace_ShapeIntersector`、`BinTools`），严禁去 link `TKHLR`/`TKDEIGES` |
| 2 | **`Cargo.lock` 与前端 `node_modules` 离线锁** | `pnpm install --offline` 报错 `ERR_PNPM_NO_OFFLINE_TARBALL`；`Cargo.lock` 共 243 包，不含 `tauri`/`wry`/`faer`/`robust`/`parry3d` | **前端严禁删改 `node_modules` 或新增任何 npm 包**；Rust 侧仅标注为 🟠 `ONLINE-GATED` 的 3 个 WP（`WP-19.3`/`24.2`/`24.3`）允许在联网时更新 `Cargo.lock`，其余 24 个 WP **零新增 crate** |
| 3 | **受限沙箱 `rustup`/`vswhere` 异常** | 沙箱若限制读取用户目录，`cargo` 可能报错 `could not create home directory 'C:\Users\zsfzr\.rustup' (os error 183)`，且 `vswhere` 返回 `[]` | **禁止**把环境故障伪报为测试跳过；`WP-18.1` 必须在 `build.rs` 加 VS2022 标准安装路径兜底；编译/测试必须在具有 `.rustup`/`cargo` 正常读取权限的环境执行 |
| 4 | **`OCCT_ROOT` 与 `CARGO_TARGET_DIR` 混用** | 缺 `OCCT_ROOT` 会静默编出无 NURBS/STEP 桥的二进制（`pipeline.sh` 会拒批）；跨分支复用同一 `target/` 会 `.rlib` 冲突 | 每个 Subagent **必须**设 `CARGO_TARGET_DIR=G:/newcad/target/wt/<WP-ID>` 与 `OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；Lead 跑 Release 发布门禁前必须 `unset CARGO_TARGET_DIR` |
| 5 | **OCCT 并发崩 (`0xc0000005`)** | 多线程并发跑 OCCT C++ FFI 会触发访问冲突 | **所有 `cargo test` 必须带 `-j 1` 且 `RUST_TEST_THREADS=1`**；`WP-18.1` 为 `nurbs.rs`/`gear.rs` 补 `OcctProcessGuard::acquire()` |
| 6 | **前端 `dist` 强绑定 SHA-256** | `apps/workbench-ui/dist` 被 `include_bytes!` 编入 `aether-app.exe` 并受 `prebuilt.integrity.sha256` 校验，且 `.gitignore` 忽略 `/apps/workbench-ui/dist/` | 修改前端后必须跑 `bash tools/ui_gate/pipeline.sh` 重建产物并刷新 manifest；提交时用 `git add -f apps/workbench-ui/dist apps/workbench-ui/prebuilt.integrity.sha256` |
| 7 | **DSH 运行时、exe 文件锁与 Shell 陷阱** | `node`/`pnpm`/`python` 位于 `tools/ui_gate/pipeline.sh` 记录的 DSH 路径；Windows 只有 `python` 无 `python3`；MSYS bash 管道 `tee \| tail` 会截断；旧 `aether-app.exe` 在运行会致 `os error 5` | 先 `taskkill //IM aether-app.exe //F`；输出先 `> log` 再 `tail`；用 `python` 不用 `python3` |
| 8 | **既有机理暗坑勿盲目复用** | `Arc2D` 死代码、草图空轮廓静默回退 `100x80` 矩形、`metrics.rs:65` 写死 `is_inner_cavity: false`、`aag.rs:112-137` 假面积 `100.0`/`270°`、`sheetmetal_3d.rs:84` `0\|2` 重复、`server.rs:42` 粗锁 | 相关 WP 必须先对准这些已知根因写 Proven-Red，再从底层彻底重写或清除 |

---

## 4. Wave 1 → Wave 8 全波次作战调度地图（严格无冲突版）

> **调度总则**：每一波启动时，直接把该波列出的 **全部 WP 同时派给独立 Subagent**；仅当该波全部实现与无记忆审查 (`REVIEW.md = 可信`) 并经过你的波尾整合及五大门禁全绿后，才开启下一波。

| 波次 | 本波全量并发 WP | Worktree 分支与目标目录 | 写域互斥要点 | 本波 Lead 收尾动作与门禁 |
|---|---|---|---|---|
| **Wave 1** | `WP-18.1`, `WP-18.4`, `WP-20.1`（3 路并发） | `.worktrees/wp-18-1` (`target/wt/wp-18-1`)<br>`.worktrees/wp-18-4` (`target/wt/wp-18-4`)<br>`.worktrees/wp-20-1` (`target/wt/wp-20-1`) | `18.1` 与 `18.4` 在 `aether-kernel-occt` 内**文件级零交集**（先合 `18.1` 的 `build.rs`，再复测 `18.4` OCCT 并行切割） | 三构建 `gates.sh W1` + `fsec_gate.sh --full` + `spec_parameterization_eval` 82 件回归 |
| **Wave 2** | `WP-18.2`, `WP-20.2`（2 路并发） | `wp-18-2`, `wp-20-2` | `18.2` 独占 `contracts`/`kernel`/`mcp`/`app`；`20.2` 独占 `aether-lang` | `gates.sh W2 --with-gate-s` + `fsec_gate.sh --full` + 圆角件 `drawing_svg`/`igs`/`measure --faces` |
| **Wave 3** | `WP-18.3`, `WP-20.3`, `WP-21.1`（3 路并发） | `wp-18-3`, `wp-20-3`, `wp-21-1` | `18.3` 与 `21.1` 在 `aether-kernel` 内按模块完全隔离（`persistent_id/auto_kernel` vs `hlr_drafting`） | `gates.sh W3` + `fsec_gate.sh --full` + TNP/AAG/AST 无损编辑/原生弧工程图测试 |
| **Wave 4** | `WP-19.1`, `WP-21.2`, `WP-22.1`, `WP-24.1`（4 路并发） | `wp-19-1`, `wp-21-2`, `wp-22-1`, `wp-24-1` | `21.2` (`hlr_drafting`+`tolerance.rs`) 与 `22.1` (`occt`+`contracts`+`parser/evaluator`) 完全不重叠；`19.1` 独享 `aether-app` 建 `SessionHub`/`jobs.rs`/模块化 `routes/` 与 `cli/ui/` | `gates.sh W4` + `fsec_gate.sh --full` + 验证 `SessionHub` SSE/Ack/`--live`/`ui undo` + `/api/sketch/solve` + `/api/edit` |
| **Wave 5** | `WP-19.2`, `WP-23.1`, `WP-24.2+WP-24.3`（3 路并发） | `wp-19-2`, `wp-23-1`, `wp-24-2-3` | `19.2` 独享 `apps/workbench-ui`；`23.1` 写 `assembly`/`mcp`/`routes/assembly.rs`；`24.2+24.3` 独享根 `Cargo.{toml,lock}` 与 `aether-fea` | Lead 将 `assembly` 路由接入 `routes/mod.rs`；跑 `gates.sh W5` + `ui_gate/pipeline.sh` + CDP CLI 控屏测试 + `fsec_gate.sh --full` |
| **Wave 6** | `WP-19.3`, `WP-20.4`, `WP-21.3`, `WP-22.2`, `WP-23.2`, `WP-24.5`（6 路并发） | `wp-19-3`, `wp-20-4`, `wp-21-3`, `wp-22-2`, `wp-23-2`, `wp-24-5` | 仅 `19.3` 改根 `Cargo.lock`（`23.2` 仅改 `aether-mcp/Cargo.toml`）；前后端全按 `features/*`、`cli/ui/*`、`routes/*` 隔离 | Lead 合入 `catalog.ts`/`PanelHost.tsx`/`routes/mod.rs`/`cli/ui/mod.rs`；跑 `gates.sh W6` + `pipeline.sh` + `verify_final.sh` + Tauri 原生窗口/双击 `.aether` 实测 |
| **Wave 7** | `WP-22.3`, `WP-23.3`, `WP-24.4`, `WP-18.5`（4 路并发） | `wp-22-3`, `wp-23-3`, `wp-24-4`, `wp-18-5` | 在 `mcp/tools_*`、`app/routes/*`、`ui/features/*`、`kernel`/`assembly` 间全文件级互斥 | Lead 合入新 Stage 入口与工具列表；跑 `gates.sh W7 --with-gate-s` + `gate_s/run.py --full`（核对**两构建 S 类 lie = 0**、`S1/S8` 解禁）+ `pipeline.sh` + `verify_final.sh` |
| **Wave 8** | `WP-25.1`（终极收口 + 发布） | `wp-25-1` | 独享整仓收尾与验收 | Fuzzing + CSRF Token + Windows OCCT CI + 全链路 `CLI↔原生GUI` 人机协同回归 + `v1.0.0` |

> **🟠 `ONLINE-GATED` 断网兜底决策权**：推进至 Wave 5 (`WP-24.2`/`24.3`) 与 Wave 6 (`WP-19.3`) 前，若目标编译环境无法联网访问 `crates.io`，立即按计划中预留的离线止损方案指示对应 Subagent 改道执行（Win32 `windows` crate 原生对话框 + 纯 Rust AMD/LDLT），不得卡死主线或造假。

---

## 5. 标准派单与审查手册（可直接复制使用）

### 5.1 【立即执行】Wave 1 三路并发 Subagent 现成任务书

#### Subagent A · `WP-18.1`（OCCT 跨平台 FFI 编译基建与 `BinTools` 检查桥）
```text
你是实现代理 wp-18-1，只负责执行《AETHER-CAD v3 演进计划》中的 WP-18.1（做完即停，严禁越界）。

1. 准备工作树（在主树 G:\newcad 执行）：
   git worktree add G:/newcad/.worktrees/wp-18-1 -b task/wp-18-1 master
   进入 G:/newcad/.worktrees/wp-18-1 施工，所有提交只进 task/wp-18-1。
2. 环境变量（每条构建/测试命令必须具备）：
   CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-1
   OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD
   RUST_TEST_THREADS=1
   一律 cargo -j 1（clippy 可 -j 2）。
3. 先读上下文（只读）：
   - docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md §0 与 WP-18.1
   - docs/NEXT_ROUND_PLAN_V3.md §3（四件套/REPORT 模板）与 §5 红线
   - crates/aether-kernel-occt/{build.rs, Cargo.toml, src/lib.rs, src/nurbs.rs, src/gear.rs}、vendor/cadrum/build.rs、Cargo.lock
4. 写域白名单（越界一票判废）：
   - crates/aether-kernel-occt/{build.rs, Cargo.toml, src/analysis_ffi.cpp, src/analysis_bridge.rs, src/lib.rs, src/nurbs.rs, src/gear.rs, tests/**}
   - crates/aether-kernel/tests/wp_i8_gear.rs（仅允许移除第 28 行 `#![cfg(all(feature = "occt", windows))]` 中的 `windows` 限制）
   - docs/evidence/waves/WP-18.1/**
5. 施工闭环：
   (a) 先写 Proven-Red 测试，在未改代码时跑红并写入 docs/evidence/waves/WP-18.1/proven_red.json；
   (b) Cargo.toml 加 [build-dependencies] cc = "1"（Cargo.lock 已有 1.13.0，禁止修改 Cargo.lock）；重构 build.rs 支持 Windows MSVC/GNU 与 Linux GCC/Clang、兼容 include/opencascade 与 inc/、缺省探测 target/occt-*、Windows 补 VS2022 标准安装路径兜底（绕开受限 shell vswhere 失败）；
   (c) nurbs.rs:362 与 gear.rs:454 FFI 前持有 crate::OcctProcessGuard::acquire()；
   (d) 新增 src/analysis_ffi.cpp 与 src/analysis_bridge.rs（仅调已链接 20 库 + BinTools::Read 无损传参）：实现 section_slice、surface_props（SLProps 法向/高斯/平均/主曲率/G0-G2）、dist_shapes、check_solid（BRepCheck_Analyzer + 壳数 + Tolerance）、extract_brep_data（解析/B-Spline 面/3D 边/2D pcurve/内外环）。
   (e) 解除 crates/aether-kernel/tests/wp_i8_gear.rs:28 的 `windows` cfg 限制，使跨平台 C++ 桥生效后非 Windows 也能实跑齿轮/螺纹/螺旋测试。
6. 验收自检：
   - cargo fmt --all -- --check
   - cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings
   - cargo test -j 1 -p aether-kernel-occt（新增 ≥5 条 OCCT FFI 单测全绿）
   - cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear（全部用例实跑通过）
   - 按五段模板撰写 docs/evidence/waves/WP-18.1/REPORT.md（含 fixed/resolved/not_covered），提交后向 Lead 发 ≤25 行实测摘要。
```

#### Subagent B · `WP-18.4`（`disc32` 性能、抽壳缺陷根治与 `R02/R03`/`S09` 接线）
```text
你是实现代理 wp-18-4，只负责执行《AETHER-CAD v3 演进计划》中的 WP-18.4（做完即停，严禁越界）。

1. 准备工作树：git worktree add G:/newcad/.worktrees/wp-18-4 -b task/wp-18-4 master
2. 环境变量：
   CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-4
   OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD
   RUST_TEST_THREADS=1；cargo -j 1。
3. 先读上下文（只读）：
   - docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md §0 与 WP-18.4
   - docs/evidence/waves/WP-K11/REPORT.md、docs/evidence/waves/WP-K10/REPORT.md
   - crates/aether-kernel/src/{exact_boolean.rs, healing.rs, brep.rs, auto_kernel.rs}、crates/aether-kernel-occt/src/features.rs、crates/aether-app/src/server.rs
4. 写域白名单（与 WP-18.1 严格文件互斥，越界作废）：
   - crates/aether-kernel/src/{exact_boolean.rs, healing.rs, brep.rs, auto_kernel.rs}
   - crates/aether-kernel/tests/**
   - crates/aether-kernel-occt/src/features.rs
   - crates/aether-app/src/server.rs
   - docs/evidence/waves/WP-18.4/**
5. 施工闭环：
   (a) 先写 disc32 超时、二次抽壳 panic、超厚内腔假包围盒的 Proven-Red 测试，落盘 docs/evidence/waves/WP-18.4/proven_red.json；
   (b) exact_boolean.rs:1244-1256 放开「2 平行平面帽 + 1 同轴外圆柱 + 钻孔严格位于环带内」O(1) direct-trim 白名单；occt/features.rs 的 boolean_subtract_many 启并行批量切割；
   (c) brep.rs:582 QuantizedVertex::from_vec 补 !is_finite()/越界检查返 Err；healing.rs:786 内腔翻转不可行时显式 Err 拒绝，禁用假包围盒 apply_holed_shell；
   (d) server.rs /api/evaluate 接通 budget_ms 实测超时控制，S09 部分圆角 warning 透传。
6. 验收自检：
   - fmt + clippy（default 与 --no-default-features 双通）
   - cargo test -j 1 -p aether-kernel -- --nocapture（disc32 ≤ 1.5s）
   - 验证 cargo test -j 1 -p aether-app --test spec_parameterization_eval（82 件 CATIA 基线零回归）；二次抽壳不 panic；局部超厚抽壳显式报错
   - 撰写 docs/evidence/waves/WP-18.4/REPORT.md 并向 Lead 发 ≤25 行摘要。
```

#### Subagent C · `WP-20.1`（`PlanarSketchSolver` 工业化扩充）
```text
你是实现代理 wp-20-1，只负责执行《AETHER-CAD v3 演进计划》中的 WP-20.1（做完即停，严禁越界）。

1. 准备工作树：git worktree add G:/newcad/.worktrees/wp-20-1 -b task/wp-20-1 master
2. 环境变量：CARGO_TARGET_DIR=G:/newcad/target/wt/wp-20-1；RUST_TEST_THREADS=1；cargo -j 1。
3. 先读上下文（只读）：
   - docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md §0 与 WP-20.1
   - crates/aether-math/src/sketch_solver.rs 与 crates/aether-math/tests/
4. 写域白名单：
   - crates/aether-math/src/sketch_solver.rs
   - crates/aether-math/tests/**
   - docs/evidence/waves/WP-20.1/**
5. 施工闭环：
   (a) 先写 Proven-Red 用例覆盖 Arc2D 求解、同心/等长/角度/构造线/过约束冲突反馈与越界 ID 返回 Err（禁止 panic），写入 proven_red.json；
   (b) 将死代码 Arc2D 接入求解器变量体系；实现 Angle、EqualLength、EqualRadius、Concentric、Midpoint、PointOnCircle、PointOnLine、FixX/FixY、TangentArcLine/TangentArcArc、construction 构造线标志、Spline2D 支持与完备边界检查；
   (c) 跑 cargo fmt --all -- --check、cargo clippy -j 2 -p aether-math --all-targets -- -D warnings、cargo test -j 1 -p aether-math（新增 ≥10 条测试全绿）；
   (d) 撰写 docs/evidence/waves/WP-20.1/REPORT.md，向 Lead 发 ≤25 行实测摘要。
```

---

### 5.2 Wave 2–8 通用实现 Subagent 任务书模板
```text
你是实现代理 wp-{{WP_SLUG}}，只负责执行《AETHER-CAD v3 演进计划》中的 {{WP_ID}}（做完即停，严禁越界）。

1. 工作树与环境：
   git worktree add G:/newcad/.worktrees/{{WP_SLUG}} -b task/{{WP_SLUG}} master
   export CARGO_TARGET_DIR=G:/newcad/target/wt/{{WP_SLUG}}
   export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
   export RUST_TEST_THREADS=1
   一律 cargo -j 1；禁止改动 apps/workbench-ui/node_modules；非 🟠 ONLINE-GATED 严禁新增 Cargo/npm 依赖；禁止向 master 提交。
2. 先读：
   - docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md §0、{{WP_ID}} 小节及 §4 对应波次说明
   - docs/NEXT_ROUND_PLAN_V3.md §3 与 §5 红线
   - 本 WP 指定的只读上下文文件：{{READ_CONTEXT}}
3. 写域白名单（越界一票作废）：
   {{WRITE_SCOPE}}
   - docs/evidence/waves/{{WP_ID}}/**
   （若涉及共享总表注册，仅编写模块化子文件，勿修改主入口路由/总目录）
4. 施工与验收：
   - 先落盘 docs/evidence/waves/{{WP_ID}}/proven_red.json；
   - 实现核心逻辑（若涉及 UI / SessionHub，必须同步接入 SSE/Ack 协议与 `aether ui`）；
   - 跑 fmt + clippy -D warnings + 隔离单测（双构建 default & --no-default-features）；若涉及 UI 另跑 tsc --noEmit + vitest run；
   - 撰写 docs/evidence/waves/{{WP_ID}}/REPORT.md（含 fixed / resolved / not_covered 三数），向 Lead 报 ≤25 行实测结果。
```

---

### 5.3 独立无记忆审查 Subagent 任务书模板（每个 WP 合并前必派）
```text
你是独立无记忆审查代理，只认代码、git diff 与现场命令实测输出，请审查 {{WP_ID}}（worktree: G:/newcad/.worktrees/{{WP_SLUG}}，分支 task/{{WP_SLUG}}，基线 master @ {{BASE_SHA}}）。

1. 范围与红线审计：
   - 在 worktree 运行 git diff --stat {{BASE_SHA}}..HEAD，核对 100% 落在 {{WP_ID}} 写域白名单内；
   - 核对未删除、跳过（#[ignore]）或放宽既有断言/容差。
2. 根因与破坏性验证（最关键）：
   - 对照 crates/ 实现代码核实是否命中根因，而非仅在表层压住错误或静默降级；
   - 查看 docs/evidence/waves/{{WP_ID}}/proven_red.json，临时用 git stash / 注释核心实现 hunk 复跑验收测试确认**确实会变红**，随后还原确认变绿。
3. 现场复跑与实时操控验证：
   - 设 CARGO_TARGET_DIR=G:/newcad/target/wt/{{WP_SLUG}}、RUST_TEST_THREADS=1、OCCT_ROOT，现场复跑 {{WP_ID}} 全部判据测试 + clippy -D warnings + --no-default-features；
   - 若涉及 UI / SessionHub：核查真实 SSE/Ack 流、`aether --live ui` 实时驱动与状态回读，或跑 CDP 核查 hitsSelf=true / delivered=true；
   - 核查失败路径是否诚实返回非 2xx / Err 与明确原因。
4. 签发结论：
   写入**并 `git add` + `git commit` 到 `task/{{WP_SLUG}}` 分支**的 `docs/evidence/waves/{{WP_ID}}/REVIEW.md`（避免后续 `git worktree remove --force` 误删未提交评审记录！），明确裁定：「可信（准予合并）」/「有条件可信（附阻塞项）」/「不可信退回」。禁止在未实测全部判据时签发可信。
```

---

## 6. 每波合并流程、五大权威门禁与异常恢复 SOP

### 6.1 Lead 波尾合并与胶水整合流程
待同波所有 Subagent 的 `REVIEW.md` 均签为 `可信` 后，**依次在主树 `G:\newcad` 执行（禁止并发跑门禁）**：
1. **逐个合并并清理临时资源**：
   ```bash
   cd /g/newcad
   git merge --no-ff task/<wp-slug> -m "feat(<wp-slug>): ..."
   git worktree remove G:/newcad/.worktrees/<wp-slug> --force
   git branch -d task/<wp-slug>
   rm -rf G:/newcad/target/wt/<wp-slug>   # 及时释放每个 worktree 约 8-12GB 构建体积
   ```
2. **波间共享总表胶水接线**（仅在 Wave 3/4/5/6/7 结束时由 Lead 统一合入）：将本波新增的 `routes/*.rs`、`cli/ui/*.rs`、`mcp/tools_*.rs`、`workbench-ui/src/commands/catalog.ts` 与 `PanelHost.tsx` Stage 分发器串联，并单独提交一条胶水 commit。
3. **跑全套权威门禁**（务必保证此刻零 Subagent 在后台编译）：
   ```bash
   export PATH="/c/Users/zsfzr/.cargo/bin:/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"
   export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
   export RUST_TEST_THREADS=1

   # 先杀掉可能锁住 target/release/aether-app.exe 的旧进程
   taskkill //IM aether-app.exe //F 2>/dev/null || true

   # 门禁 1：三构建门禁（fmt + 2×clippy + 3×cargo test + 测试名零丢失台账）
   bash tools/lead_gate/gates.sh W_<n> [--with-gate-s]

   # 门禁 2：FSEC 全链路物理/STEP 审计（确保 P0=P1=P2=0）+ 自动刷新 test_counts.json 与 docs_gate
   bash tools/fsec_gate.sh --full

   # 门禁 3（若本波触 UI / SessionHub / Desktop 壳）：rebuild dist + SHA-256 manifest + release exe + 离线包门
   bash tools/ui_gate/pipeline.sh

   # 门禁 4（若本波触 UI 交互或 CLI<->GUI 协同）：真实 Chromium 交互点击/布局 + --live ui 闭环
   bash tools/ui_audit/verify_final.sh

   # 门禁 5：文档一致性校验（含 PHASE16_REPORT / CAPABILITY_SCOPE / README）
   python tools/docs_gate/check.py
   python tools/docs_gate/check_final_consistency.py
   ```
4. **若本波触发 `apps/workbench-ui/dist` 更新**：记得 `git add -f apps/workbench-ui/dist apps/workbench-ui/prebuilt.integrity.sha256` 与源码同 commit 提交。
5. 产出 `docs/evidence/waves/W_<n>/WAVE_SUMMARY.md`（≤ 30 行），确认干净后开启下一波全量并发。

### 6.2 异常与阻塞快速处置矩阵

| 异常现象 | Lead 正确处置动作 | 严禁动作 |
|---|---|---|
| Subagent 静默结束但 `git log task/<wp>` 无提交 | 重启该 Subagent，附极简指令「先写 5 行实施计划并立刻落第一处修改与 Proven-Red」 | 不要替它写代码 |
| Subagent 越界改动白名单外文件 | 立即退回并在其 worktree 执行 `git checkout -- <越界文件>`；若属共享总表设计缺失，记录后在波尾 Lead 统一承接 | 禁止带着越界 diff 直接合并 |
| `gates.sh` 因 `test_names_*` 台账红或某测挂 | 在主树用 `git bisect` 定位到具体 WP，**仅回滚或派原代理修复该 WP** | 禁止删改 `docs/evidence/waves/W0/test_names_*.txt` |
| 同一 WP 连续 3 次修不过判据 | 令代理停止硬猜，提交「阻塞分析报告（现象/已试方案/根因判断/需改契约或拆包建议）」；必要时拆分子包或转显式拒绝 | 禁止为了绿灯放宽容差或删断言 |
| 沙箱拒绝访问 `.rustup` 或 `.dsh` 工具 | 切换至已授权环境变量/工作区执行真实命令 | 禁止伪造「环境受限无法运行所以跳过测试」的假 PASS |
| 遇到 🟠 `ONLINE-GATED` 无网失败 | 按计划 §3 写明的止损备选（如 `WP-19.3` 改 `windows` crate 原生框、`WP-24.2` 改纯 Rust LDLT）切换实施并在 `REPORT.md §5` 如实记录 | 禁止无限期停滞整个后续波次 |

---

> **交接完毕。** 你当前处于干净主干 `master @ 32af2b1`，Wave 1 的三个并发工作包（`WP-18.1`、`WP-18.4`、`WP-20.1`）已完全写域互斥并配有立即可用的完整任务书。完成 §2.2 基线 4 连检后，请立即启动 Wave 1 全速推进！
