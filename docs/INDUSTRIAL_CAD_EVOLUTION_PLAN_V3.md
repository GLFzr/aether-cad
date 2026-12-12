# AETHER-CAD 全面工业级演进 · Subagent 深度执行计划（v3 · 原生 GUI ＋ CLI 实时操控双层架构）

> **版本变更（v2 → v3）**：根据核心产品定位，将「**原生工业级 GUI（Tauri v2 / WebView2）＋ 底层 CLI 实时双向操控表层 GUI（Session Hub + SSE/Ack 控制总线 + `aether --live` / `aether ui`）**」提前为前置底座 **Phase 19**（紧接 Phase 18 内核打通之后、所有新工作台开发之前），并保留 `--headless` 默认孤立模式以 100% 兼容既有 CI/C1–C8 契约。
> **基线状态**：`master @ 32af2b1`（740 commits；12 crates / 253 文件 / 165,993 行 Rust ＋ `apps/workbench-ui` 274 文件 / 52,840 行 TS/TSX；Windows 产品门禁 926 passed；UI 551 passed；FSEC 861 实例 `P0=P1=P2=0`；Gate-S 产品默认 S 类 lie = 0）。
> **执行方式**：供 **Lead Agent + 并行 Subagent** 体系逐波执行，严格执行「写域白名单 + Proven-Red + 无记忆独立审查 `REVIEW.md` + 机器门禁」。

---

## 0. 五路深度调研确认的仓库硬边界（开工必读）

任何 Subagent 不得违反以下 **6 条已实测验证的仓库约束**：

1. **OCCT 预编译库缺失 `TKHLR` 与 `TKDEIGES`**：`target/occt-prebuilt/*` 与 Linux 归档因 `vendor/cadrum/build.rs:134, 418-419` 的 `prune_except` 只含 **20 个静态库**（`TKernel..TKDESTEP`），经 `dumpbin` 实测 **无 `TKHLR.lib` 与 `TKDEIGES.lib`**。**主路径（Path A）** 只用已链接的 20 个库（`BRepAlgoAPI_Section`、`BRepExtrema_DistShapeShape`、`BRepLProp_SLProps`、`MakePipeShell`、`MakeFilling`、`MakeOffsetShape`、`MakeThickSolid`、`BRepFilletAPI_MakeFillet`、`MakeDraft`、`IntCurvesFace_ShapeIntersector`、`BinTools`）抽提精确几何并驱动 `Iges53Exporter` 与 `hlr_drafting`。
2. **跨平台 OCCT FFI 编译**：`crates/aether-kernel-occt/build.rs:167-220` 当前锁死 `windows + msvc + inc/` 且受限沙箱 `vswhere` 会失败；`Cargo.lock:340` **已包含 `cc = "1.13.0"`**，可零锁文件改动用于重构跨平台编译，并在 `nurbs.rs`/`gear.rs` 补 `OcctProcessGuard::acquire()`。
3. **MIT 许可与离线 `Cargo.lock`**：根 `LICENSE` 与 `cadrum` 均为 **MIT**，禁止进程内接入 GPL/AGPL/LGPL 网格库（Gmsh/TetGen/Netgen）。`Cargo.lock`（243 包）不含 `faer`、`robust`、`tauri`、`wry`，需联网从 `crates.io` 拉取的包已单独标为 🟠 `ONLINE-GATED` 并配离线止损备选。
4. **前端离线 `node_modules` 锁死**：`apps/workbench-ui` 实测 `pnpm install --offline` 失败（`ERR_PNPM_NO_OFFLINE_TARBALL`），**严禁删改 `node_modules` 或新增任何 npm 依赖**；所有新工作台与实时控制桥全基于已有 `React 19 + Three.js 0.170 + Tailwind 3.4 + Zustand 5` 实现。
5. **GUI ↔ CLI 实时协同双模纪律（v3 新增核心架构）**：
   - **默认孤立无头模式（`aether <cmd>` / `--headless`）**：保持现有 18 ms 进程内 `dispatch_http`，绝不误连人桌面打开的图形窗口，保证 CI 与 C1–C8 确定性零回归。
   - **实时操控模式（`aether --live <cmd>` / `AETHER_LIVE=1` / GUI 内置终端）**：自动发现 `~/.aether/sessions/active.json` 连接到正在运行的原生 GUI 会话中枢（Session Hub），使模型求值、编辑、装配、FEA 与 **`aether ui <subcmd>` 表层界面指令**实时双向同步，且与人的鼠标操作共享**同一条 Rust Undo/Redo 栈**。
6. **既有代码暗坑不可盲目复用**：`sketch_solver.rs` 中 `Arc2D` 为死代码、`parser.rs` 草图丢单位/负号、`evaluator.rs` 丢求解器状态且忽略圆/弧；`rewriter.rs` 缺语句/管道/草图 `span`；`aether-kernel-occt/metrics.rs:65` 写死 `is_inner_cavity: false`；`aether-decompiler/aag.rs:112-137` 写死假面积 `100.0`/二面角 `270°`；`sheetmetal_3d.rs:84` `0|2` 重复分支；`server.rs:42` 全程持有单一粗粒度 `Mutex<AetherMcpServer>`；`disc32` 因 `exact_boolean.rs:1248` `same_sense` 退化；`WP-K10` 因 `brep.rs:582` `QuantizedVertex` 未防溢出而 panic。

---

## 1. 原生 GUI ＋ 底层 CLI 实时控制架构设计（核心总览）

```
┌────────────────────────────────────────────────────────────────────────────┐
│  Native Desktop Window (`aether-workbench` · Tauri v2 / WebView2 / WK)     │
│  - 原生 OS 菜单栏 / 快捷键(不受浏览器劫持) / 文件关联双击(.aether/.stp) │
│  - 多标签多文档工作区 + 8 大专业 Stage（草图/建模/曲面/钣金/装配/出图/FEA）│
│  - React 19 + Three.js WebGL2 硬件视口 + 内置 Live CLI 控制台            │
└───────────────▲────────────────────────────────────────┬───────────────────┘
                │ 1) SSE 事件流 (/api/session/events)     │ 2) 用户操作 / UI Ack
                │    & UI 状态镜像 / Tauri IPC           │    (含 TNP 选中集/相机)
┌───────────────┴────────────────────────────────────────▼───────────────────┐
│  Rust Session Hub (`crates/aether-app/src/session_hub.rs` + `server.rs`)   │
│  - 唯一事实源：多文档 AST、Snapshots、TNP 选中集、草图/装配/图纸/FEA 状态  │
│  - **统一 Undo/Redo 事务栈**（GUI 点击与 CLI `--live` 修改共用同一历史栈）│
│  - 异步作业队列 (`JobManager`)：长耗时 FEA/网格剖分不阻塞 GUI 与健康检查   │
│  - 动态空闲端口 (`127.0.0.1:0`) + 随机 `X-Aether-Token` + 会话发现文件      │
│    `~/.aether/sessions/active.json`                                        │
└───────────────▲────────────────────────────────────────┬───────────────────┘
                │ 3) `aether --live <cmd>`               │ 4) `aether <cmd>` (默认)
                │    & `aether ui <subcmd>`              │    进程内隔离无头执行
        ┌───────┴────────┐                       ┌───────┴────────┐
        │ 外部终端 / AI  │                       │  CI / 批处理   │
        │ 实时协同操控   │                       │  无头 C1-C8 门 │
        └────────────────┘                       └────────────────┘
```

**关键特性（零新增 npm 包、复用 `std::net` + 原生 `EventSource`）**：
1. **数据双向镜像**：人在 GUI 鼠标点选一个圆角面 → `SessionHub` 记下其 TNP `PersistentId` → AI 在终端敲 `aether --live ui state` 即可读到人类刚选中的面与相机姿态，紧接着跑 `aether --live edit fillet --selected --radius 3mm` → 后端重算后秒推 SSE 到原生 GUI 刷新 3D 视口，且人在 GUI 按 `Ctrl+Z` 可直接撤销刚才 CLI 的操作。
2. **表层 GUI 全程可脚本化（`aether ui` 命令族）**：包括 `ui state`、`ui camera`、`ui style`、`ui section`、`ui stage`、`ui panel`、`ui tab`、`ui select`、`ui sketch`、`ui assembly`、`ui drawing`、`ui fea`、`ui exec <catalog_id>`、`ui screenshot`、`ui undo`、`ui redo`。
3. **开发/测试同源**：无论是 Tauri 原生窗口还是 CDP 无头浏览器自动化审计（`tools/ui_audit/cdp.mjs`），走的都是同一套 HTTP + SSE + Ack 协议。

---

## 2. 全局依赖与可行性分级（Mermaid 调度图）

- 🟢 **`DETERMINISTIC`**：零外部新依赖，基于仓库现状 1–2 轮确定完成。
- 🟡 **`SPIKE-FIRST`**：中风险算法/基线回归风险，先做 1 轮假设验证 Spike 再全量落地。
- 🟠 **`ONLINE-GATED / TIME-BOXED`**：需 `crates.io` 拉取 MIT 新 crate 或高风险长尾课题，设严格止损备选。

```mermaid
flowchart TD
  %% Phase 18: Kernel Foundation
  W18_1["WP-18.1 🟢 OCCT跨平台FFI + BinTools桥"]
  W18_2["WP-18.2 🟢 M17七通道打通 (Path A)"]
  W18_3["WP-18.3 🟢 TNP进Trait + OCCT空腔 + AAG修复"]
  W18_4["WP-18.4 🟡 disc32性能 + K10抽壳 + R02/R03"]
  W18_5["WP-18.5 🟡 Gate-S残余清零 + S1/S8解禁"]

  %% Phase 19: Native GUI + Live CLI Control Bus (Moved Upfront!)
  W19_1["WP-19.1 🟢 Rust SessionHub + SSE/Ack总线 + aether ui/--live"]
  W19_2["WP-19.2 🟢 前端实时控制桥 + 多标签 + 断层修复 + 内置CLI"]
  W19_3["WP-19.3 🟠(Online) Tauri v2 原生桌面壳 + 文件关联 + 安装器"]

  %% Phase 20: Sketch + DSLv2 + Direct Modeling
  W20_1["WP-20.1 🟢 SketchSolver弧/约束完善"]
  W20_2["WP-20.2 🟢 AST Span + 草图求值修复 + /api/sketch"]
  W20_3["WP-20.3 🟢 双向AST重写 + DSLv2(fn/for/if/import)"]
  W20_4["WP-20.4 🟢 UI 2D草图 + 3D Gizmo建模 + aether ui sketch"]

  %% Phase 21: Pro 2D Drawing
  W21_1["WP-21.1 🟢 HLR原生弧/样条 + 阶梯剖/局部放大"]
  W21_2["WP-21.2 🟢 TNP尺寸绑定 + GD&T + GB图框/BOM"]
  W21_3["WP-21.3 🟢 纯Rust PDF1.4导出 + Drawing UI + aether ui drawing"]

  %% Phase 22: Class-A Surfacing & Sheetmetal
  W22_1["WP-22.1 🟡 OCCT自由曲面FFI (PipeShell/Filling/SSI/变圆角)"]
  W22_2["WP-22.2 🟢 Three.js Zebra/曲率/拔模Shader + aether ui style"]
  W22_3["WP-22.3 🟡 多折弯OCCT钣金 + 管路修复 + DSL/DXF接线"]

  %% Phase 23: Assembly & Kinematics
  W23_1["WP-23.1 🟢 装配AutoKernel化 + SE3 DOF/BOM/干涉API"]
  W23_2["WP-23.2 🟢 通用机构运动学 + 标准件统一 + 30工具对齐"]
  W23_3["WP-23.3 🟢 UI装配工作台 + aether ui assembly"]

  %% Phase 24: General B-Rep FEA
  W24_1["WP-24.1 🟢 异步作业队列 + FEA CSR/热分析/TNP面载荷"]
  W24_2["WP-24.2 🟠(Online) 稀疏LDLT + 模态Lanczos + C3D10曲面贴合"]
  W24_3["WP-24.3 🟠(Time-box) 通用3D B-Rep四面体网格 (BSP-Tet+Snap)"]
  W24_4["WP-24.4 🟢 BinaryPacket v2 + FEA UI云图 + aether ui fea"]
  W24_5["WP-24.5 🟠(Time-box) 多体Tie绑定与无摩擦惩罚接触"]

  %% Phase 25: Security, CI & Release
  W25_1["WP-25.1 🟢 Fuzzing + Windows OCCT CI + CLI协同GUI验收 + v1.0.0"]

  W18_1 --> W18_2 --> W18_3 --> W19_1 --> W19_2 --> W19_3
  W18_2 --> W19_1
  W18_4 --> W18_5
  W18_2 --> W18_5

  W20_1 --> W20_2 --> W20_3 --> W20_4
  W19_1 --> W20_3
  W19_2 --> W20_4
  W18_3 --> W20_4

  W18_2 --> W21_1 --> W21_2 --> W21_3
  W18_3 --> W21_2
  W19_2 --> W21_3

  W18_1 --> W22_1 --> W22_2
  W20_3 --> W22_1
  W19_2 --> W22_2
  W20_3 --> W22_3
  W22_1 --> W22_3
  W19_2 --> W22_3

  W18_3 --> W23_1 --> W23_2 --> W23_3
  W20_3 --> W23_1
  W19_1 --> W23_1
  W19_2 --> W23_3

  W18_3 --> W24_1 --> W24_2 --> W24_3 --> W24_5
  W19_1 --> W24_4
  W24_1 --> W24_4
  W24_2 --> W24_4
  W19_2 --> W24_4
  W22_2 --> W24_4
  W23_1 --> W24_5

  W19_3 --> W25_1
  W20_4 --> W25_1
  W21_3 --> W25_1
  W22_3 --> W25_1
  W23_3 --> W25_1
  W24_4 --> W25_1
  W24_5 --> W25_1
  W18_5 --> W25_1
```

---

## 3. 详细工作包规格（27 个 WP，按执行 Phase 编号）

### Phase 18 · 内核底座打通、TNP 下沉、性能与 Gate-S 清零（5 个 WP）

#### `WP-18.1` 🟢 OCCT 跨平台 FFI 编译基建与 `BinTools` 检查桥
- **只读上下文**：`crates/aether-kernel-occt/{build.rs, Cargo.toml, src/lib.rs, src/nurbs.rs, src/gear.rs}`、`vendor/cadrum/build.rs`、`Cargo.lock`。
- **写域**：`crates/aether-kernel-occt/{build.rs, Cargo.toml, src/analysis_ffi.cpp, src/analysis_bridge.rs, src/lib.rs, src/nurbs.rs, src/gear.rs, tests/**}`、`crates/aether-kernel/tests/wp_i8_gear.rs`（仅解除第 28 行 `windows` cfg 限制）。
- **动作**：
  1. `Cargo.toml` 加 `[build-dependencies] cc = "1"`（已在 `Cargo.lock:340` 为 `1.13.0`）。重构 `build.rs` 用 `cc::Build` 统一支持 Windows MSVC/GNU 与 Linux GCC/Clang；兼容 `include/opencascade` 与 `inc/`；`OCCT_ROOT` 缺省探测 `target/occt-*`；Windows 补 VS 标准路径保底（绕开沙箱 `vswhere` 拒访）。
  2. 在 `nurbs.rs:362`、`gear.rs:454` FFI 调用前持有 `crate::OcctProcessGuard::acquire()`。
  3. 新增 `src/analysis_ffi.cpp`（只调 20 个已链接库，通过 `Solid::write_brep` / `BinTools::Read` 无损传参）：实现 `aether_occt_section_slice`（`BRepAlgoAPI_Section`）、`aether_occt_surface_props`（`BRepLProp_SLProps` 法向/高斯/平均/主曲率/G0-G2）、`aether_occt_dist_shapes`（`BRepExtrema_DistShapeShape`）、`aether_occt_check_solid`（`BRepCheck_Analyzer::IsValid` + 壳数 + `BRep_Tool::Tolerance`）、`aether_occt_extract_brep_data`（提取所有面解析/B-Spline 表示、3D 曲线、2D pcurve 与内外环）。
- **完成判据**：`crates/aether-kernel-occt/tests/` 新增 ≥5 条 OCCT FFI 单测绿；移除 `wp_i8_gear.rs:28` 的 `windows` 限制后，Linux 与 Windows `occt` 均能实跑并通过 `cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear`。

#### `WP-18.2` 🟢 消除 M17 七通道割裂（Path A：零 OCCT 重编打通 HLR/图纸/IGES/剖面/曲率/SDF/面测距）
- **前置**：`WP-18.1`
- **写域**：`crates/aether-contracts/**`、`crates/aether-kernel/src/{auto_kernel.rs, hlr_drafting.rs, iges_io.rs, tessellator.rs}`、`crates/aether-mcp/src/tools.rs`、`crates/aether-app/src/{server.rs, cli/selection.rs}`。
- **动作**：
  1. `aether-contracts`（v4.0）增加 `section_cut`、`surface_analysis`、`min_distance_subshapes`、`export_iges_bytes`、`extract_drafting_brep` 默认 `Err` trait 方法。
  2. `AutoKernel` 对 OCCT 持有句柄路由至 `WP-18.1`：抽提精确几何与 `IntCurvesFace_ShapeIntersector` 遮挡喂给 `hlr_drafting` 与 `Iges53Exporter`（Type `126/128/144`）；打通剖面、曲率连续性、SDF 与 `measure --faces a,b`。
- **Proven-Red**：带 R1 圆角盒在基线调 `export drawing_svg`/`hlr_svg`/`igs`/`measure --faces` 全部 409/501/exit 3-4。
- **完成判据**：带圆角/倒角/抽壳/齿轮/导入 STEP 实体全部 exit 0；IGES 重解析或实体校验通过；`drawing_svg` 含真圆角弧投影与尺寸。

#### `WP-18.3` 🟢 TNP `PersistentId` 进 `GeometryKernelTrait`、OCCT 空腔修复与 Decompiler `aag.rs` 修复
- **前置**：`WP-18.2`
- **写域**：`crates/aether-contracts/**`、`crates/aether-kernel/src/{persistent_id.rs, tessellator.rs, auto_kernel.rs}`、`crates/aether-kernel-occt/src/metrics.rs`、`crates/aether-decompiler/src/aag.rs`。
- **动作**：修复 `aether-kernel-occt/metrics.rs:65` 写死的 `is_inner_cavity: false`（由壳朝向/射线奇偶实算）；将 `PersistentId` 逻辑提升为基于 `Face/EdgeMetadataContract` + `[post, src]` 历史并写入 `GeometryKernelTrait` 与 `Face/EdgeMetadataContract.persistent_id: Option<u64>`；修复 `aether-decompiler/aag.rs:112-137` 写死假面积 `100.0` 等常数的 bug。
- **完成判据**：`occt_box_with_fillet_and_hole_rebinds_persistent_ids_across_param_edit` 与 `decompiler_aag_reads_real_step_face_areas_and_dihedrals` 全绿。

#### `WP-18.4` 🟡 `disc32` 性能、抽壳缺陷根治与 `R02/R03`/`S09` 接线
- **写域**：`crates/aether-kernel/src/{exact_boolean.rs, healing.rs, brep.rs, auto_kernel.rs}`、`crates/aether-kernel-occt/src/features.rs`、`crates/aether-app/src/server.rs`。
- **动作**：
  1. `exact_boolean.rs:1244-1256` 开放「2 平行平面帽 + 1 同轴外圆柱 + 钻孔严格位于环带内」的 O(1) direct-trim 白名单，OCCT `boolean_subtract_many` 启并行批量切割（验证 `spec_parameterization_eval` 82 件 CATIA 基线零回归）。
  2. `brep.rs:582` `QuantizedVertex::from_vec` 加 `!is_finite()`/越界检查返 `Err` 防二次抽壳 panic；`healing.rs:786` 对内腔翻转不可行时拒绝 `Err` 不走假包围盒 `apply_holed_shell`；接通 `/api/evaluate` `budget_ms` 与 `S09` 部分圆角 warning 透传。
- **完成判据**：`disc32` `≤ 1.5 s`；`spec_parameterization_eval` 全绿；二次抽壳不 panic；局部超厚抽壳显式拒绝。

#### `WP-18.5` 🟡 Gate-S 残余清零与 `S1` / `S8` 解禁
- **前置**：`WP-18.2`, `WP-18.4`
- **写域**：`tools/gate_s/**`、`crates/aether-kernel/src/{exact_features.rs, brep.rs, step_io.rs}`、`crates/aether-app/src/routes/eval.rs`、`docs/CAPABILITY_SCOPE.md`。
- **动作**：修补 `R03` 源码超限拒答、`A06` loft 水密、`E2` 圆柱精确拓扑边、`M24` 剥离/冲突告警、`M15` FEA 标 `degraded:true`；修复 `tools/gate_s/model.py:661` 读 `snapshots[0]` 掩盖后步 `degraded` 的 bug（解析 S-lie 归零）；安装 `K8/K9/D6/K10(BREP_WITH_VOIDS)` 用例并证明多特征布尔链误差 `≤ 0.005%` 解锁 `S1`/`S8`。
- **完成判据**：`Gate-S` 两构建 **S 类 lie 均 = 0**，`fixed_ratio ≥ 0.90`，`CAPABILITY_SCOPE.md` S1/S8 已解禁。

---

### Phase 19 · 原生工业级 GUI 底座：Session Hub + 实时双向 CLI↔GUI 控制总线 + Tauri v2 原生壳（3 个 WP）

> **为什么提前至 Phase 19**：先把“原生桌面窗口 + 会话中枢 + CLI 实时操控总线”建成底座，此后 Phase 20–24 新增的草图、工程图、曲面、装配、FEA 五大工作台天生接入同一套实时总线，避免后期大面积返工。

#### `WP-19.1` 🟢 Rust `SessionHub`、统一 Undo/Redo、SSE/Ack 实时控制总线与 `aether --live` / `aether ui` CLI
- **前置**：`WP-18.2`, `WP-18.3`, `WP-20.2`, `WP-20.3`
- **写域**：`crates/aether-app/src/{session_hub.rs（新）, jobs.rs（新）, server.rs, routes/**（新模块化拆分）, commands.rs, main.rs, cli/mod.rs, cli/live.rs（新）, cli/edit.rs（新）, cli/ui/mod.rs（新模块化目录）}`、`docs/cli_parity.json`。
- **精确动作**（零新增 Rust crate 依赖，纯 `std::net` + `std::sync`）：
  1. **构建 `SessionHub` 多文档会话中枢与 `JobManager` 异步队列**：拆分 `server.rs:42` 粗粒度锁；`SessionHub` 管理多打开文档 `DocumentState`（`doc_id`, `path`, `dirty`, `source_code`, `snapshots`, `selected_tnp_ids`, `active_stage`, `sketch_session`, `assembly_state`, `drawing_sheet`, `fea_state`），并维护 **统一 Undo/Redo 事务栈**（GUI `Ctrl+Z` 与 CLI `undo` 共享同一历史栈）；`jobs.rs` 托管耗时求解任务保证健康检查 `< 5 ms`。
  2. **SSE 实时推送 + UI 控制指令队列与模块化路由（`server.rs` + `routes/`）**：
     - `GET /api/session/events`：原生 HTTP `text/event-stream` 长连接，向 GUI 实时推送 `doc_updated`、`snapshot_ready`、`ui_command`（附唯一 `cmd_id`）、`job_progress` 事件；
     - `POST /api/ui/state`（GUI 上报当前视口状态镜像：`camera_pose`、`display_style`、`stage`、`active_tab`、`selected_tnp_ids`、`sketch_dof`、`open_panels`）；
     - `POST /api/ui/command` & `POST /api/ui/ack`（CLI/AI 发送 UI 指令后阻塞等待 GUI 执行完成并返回 `ack` 结构化回执，超时 5 s 报明确超时错误）；
     - 同时接通 `POST /api/sketch/solve`（调用 `WP-20.2`）与 `POST /api/edit`（调用 `WP-20.3` AST 重写器），预留 `routes/{assembly,drawing,sheetmetal,fea,eval}.rs` 模块化子文件；
     - 绑定动态端口 `127.0.0.1:0` + 生成每会话随机鉴权 `X-Aether-Token`，把 `{ pid, port, token, started_at }` 写入 `~/.aether/sessions/active.json`（退出清理）。
  3. **CLI 双模、`aether edit` 与 `aether ui` 模块化命令族**：
     - 保留默认孤立进程内无头模式；新增全局参数 `--live` / `--session <pid>` / `--headless`（及环境变量 `AETHER_LIVE=1`）：`--live` 模式下 `eval`/`edit`/`rollback`/`export` 等命令通过 HTTP+Token 发往活着的 `SessionHub`，更新实时广播给 GUI；
     - 接通一级命令 `aether edit`（更新 `docs/cli_parity.json` 使 `edit.deleteFeature` 转 `covered`）；新增 `aether ui <subcmd>`（模块化拆分 `cli/ui/`）：`state`、`camera`、`style`、`section`、`stage`、`panel`、`tab`、`select`、`exec <catalog_id>`、`undo`、`redo`、`screenshot`。
- **Proven-Red**：当前 `aether eval` 启动新进程，运行中的 `serve` 内存完全无感知；`server.rs` 无 SSE/UI 控制端点。
- **完成判据**：集成测试启动 `LiveAppBackend` + 模拟 SSE 客户端（或真 headless 客户端），验证 `aether --live eval` 触发 SSE 事件推送、`aether --live ui camera --view iso` 收到真实客户端 Ack 并更新 `ui/state`、CLI `edit` 改动可被 `ui undo` 回滚；`/api/sketch/solve` `< 10 ms`；默认无 `--live` 测试 C1–C8 100% 不受影响。

#### `WP-19.2` 🟢 前端实时控制桥、多标签文档、内置 Live CLI 控制台与状态断层修复
- **前置**：`WP-19.1`
- **写域**：`apps/workbench-ui/src/{config/runtime.ts, api/, store/, integration/, layout/, commands/, features/capabilities/, features/viewport/, features/cli-console/（新）}`。
- **精确动作**（严格零新增 npm 依赖）：
  1. **接入实时控制桥（`api/sessionBridge.ts`）**：建立原生 `EventSource` 订阅 `/api/session/events`（断线自动指数退避重连）；收到 `doc_updated` 自动按 `BinaryMeshPacketHeader` 拉取网格刷新 `Viewport3D`、特征树与参数表；收到 `ui_command` 立即路由至 `commandRegistry` / `ViewportEngine` / `uiStore` 并调用 `/api/ui/ack` 回传真实执行结果与新 UI 状态；用户鼠标点选面/边/切换视角/切换 Stage 时节流上报 `/api/ui/state`。
  2. **彻底去除 `7878` 硬编码**：`runtime.ts` 优先读宿主注入全局变量 `window.__AETHER_RUNTIME__` 或 `window.location.origin`（仅 Vite `5173` 开发模式回退默认）。
  3. **多标签页多文档 + 统一全局 Undo/Redo + 内置实时终端抽屉**：顶部 AppBar 增设多文档标签栏（支持新建/切换/未保存 `*` 提示）；底部抽屉新增「CLI 实时终端」页签（用户或内置 AI 可直接在窗口底栏敲 `eval` / `ui camera iso` / `ui select` 并实时看到上面 3D 画面响应）。
  4. **收口 W9 / W10 前端遗留**：统一 `Viewport3D` 与 `InspectorPanel` 的边选中 store；修复 `PanelHost.tsx` 同步 `uiStore.activePanelTab`；修复 `CommandBar.tsx` 真正随 `uiStore.stage` 切换；合并全套 `i18n/{zh-CN,en}.ts`（英文模式零中文残留）；同步 `catalog.ts` & `grouping.ts` 至 30 工具；`vite.config.ts` 加 `manualChunks` 拆分 `three` chunk；补齐 ViewCube 自由拖拽轨道与 Three.js Stencil 剖切封盖。
- **完成判据**：`tsc --noEmit` 0 错 + `vitest` 全绿 + `tools/ui_gate/pipeline.sh` 全绿 + CDP 测试实测“外部 CLI 发 `ui camera` / `ui stage` / `eval` 后浏览器 DOM 与 Canvas 真实变化并 Ack”。

#### `WP-19.3` 🟠（Online `crates.io`）Tauri v2 原生桌面壳、Win32 原生对话框与安装器验证
- **前置**：`WP-19.2`
- **在线依赖与止损条款**：从 `crates.io` 拉取 `tauri` v2（MIT，复用宿主机实测已装 WebView2 `158.0.4370.45`）。*若目标编译机严格断网，启用止损备选：用 `Cargo.lock` 已有的 `windows` crate 实现 Win32 原生 `IFileOpenDialog`/`IFileSaveDialog` + 无地址栏 `--app` 随机端口窗口，同样关闭文件保存与端口限制，不阻塞后续 Phase 20–24*。
- **写域**：`apps/desktop-tauri/**`（新）、`Cargo.toml`、`Cargo.lock`、`installer/aether-cad.iss`、`tools/package/make_release.ps1`。
- **动作**：创建独立桌面二进制 `aether-workbench`（Tauri v2 内嵌 `SessionHub` 后端线程 + `apps/workbench-ui/dist`，注入随机端口与 `X-Aether-Token`，彻底接管 OS 原生菜单、`Ctrl+N/O/S/W/Z` 快捷键、文件拖拽打开及 `.aether`/`.stp` OS 双击关联启动）；完善跨平台 Windows Inno Setup（实测静默安装/卸载）与 Linux/macOS 打包脚本。
- **完成判据**：原生窗口启动无浏览器 Chrome UI；`Ctrl+W`/`Ctrl+N` 由应用接管不关闭标签崩溃；双击 `.aether` 文件直接唤起原生 GUI 并可用 CLI `aether --live ui state` 实时控制它。

---

### Phase 20 · 交互式参数化草图、双向 AST 与 3D 交互建模（4 个 WP）

#### `WP-20.1` 🟢 `PlanarSketchSolver` 工业化扩充
- **写域**：`crates/aether-math/src/sketch_solver.rs`、`crates/aether-math/tests/`。
- **动作**：把死代码 `Arc2D` 接入求解变量；新增 `Angle`、`EqualLength`、`EqualRadius`、`Concentric`、`Midpoint`、`PointOnCircle`、`PointOnLine`、`FixX`/`FixY`、`TangentArcLine`/`TangentArcArc` 与 `construction` 构造线、`Spline2D`；全部 ID 索引改边界校验返 `Err`。
- **完成判据**：10+ 条新单测覆盖弧/同心/等长/角度/过约束冲突 ID 报告全绿。

#### `WP-20.2` 🟢 `.aether` 草图语言修复、AST 完整 Span 与纯 Rust `solve_sketch_json`
- **前置**：`WP-20.1`
- **写域**：`crates/aether-lang/src/{ast.rs, parser.rs, evaluator.rs, sketch.rs}`。
- **动作**：AST 全节点补 `SourceSpan`；修复 `parser.rs` 丢单位、丢负号与 `@param` 表达式缺失；`evaluator.rs` 传 `env` 进草图、拒绝过约束/不收敛草图；重写轮廓抽取支持圆/弧/内外孔，**彻底删除无有效轮廓时静默回退 100×80mm 矩形的谎言**；提供 `aether_lang::sketch::solve_sketch_json`（`< 10 ms`，由 `WP-19.1` 挂入 HTTP `/api/sketch/solve`）。
- **完成判据**：`sketch_circle_with_hole_extrudes_exact_annulus`、`sketch_overconstrained_fails_loudly`、`sketch_solve_json_under_10ms` 全绿。

#### `WP-20.3` 🟢 双向 AST 重写器 v2 & `.aether` DSL v2
- **前置**：`WP-20.2`
- **写域**：`crates/aether-lang/src/{lexer.rs, ast.rs, parser.rs, evaluator.rs, rewriter.rs}`。
- **动作**：`rewriter.rs` 实现无损 `delete_feature_step`（含依赖审计）、`suppress`/`unsuppress`、`reorder`、`upsert_feature_args`、`upsert_sketch_block`（供 `WP-19.1` 统一暴露 `POST /api/edit` 与 CLI `edit`）；DSL v2 增加标量 `let`、三角/数学函数、`if/else`、`for`、`fn` 自定义特征宏、`import` 模块；验证增量 DAG 缓存 `cache_hits > 0`。
- **完成判据**：`ast_rewriter_delete_suppress_reorder_roundtrip` 与 `dsl_v2_fn_for_if_import_and_cache_hits` 绿。

#### `WP-20.4` 🟢 UI 交互式 2D 草图画布 + 3D 选面/Gizmo 建模 + `aether ui sketch` 实时协同
- **前置**：`WP-18.3`, `WP-19.2`, `WP-20.3`
- **写域**：`apps/workbench-ui/src/features/{sketch/**, modeling/**, standards/**, tree/**}`、`crates/aether-app/src/cli/ui/sketch.rs`。
- **动作**（零新增 npm 依赖）：
  1. 2D Sketch 画布（SVG 矢量交互层 + Three.js 正视相机对齐）：选基准面或 3D 平面面进入草图 → 自动捕捉绘制直线/矩形/圆/三点弧/槽口/构造线 → 添加约束与 `@param` 标注 → 蓝/绿/红三色约束反馈 + DOF 计数 → 退出调 `upsert_sketch_block` 写回 `.aether`；
  2. 3D `Picker` 拾取面/边自动绑定 `PersistentId` 生成语义选择器，特征面板配 3D 拖拽柄（拉伸长度/圆角半径）与 Ghost 预览；接入 `aether-standards` 63+ 标准件浏览面板；特征树集成真删除/抑制/排序/回滚；
  3. **`aether ui sketch` CLI 实时协同接口**：支持 CLI 实时进入/添加草图图元与约束/退出草图，在原生 GUI 实时渲染绘制过程并读回 DOF。
- **完成判据**：`pipeline.sh` + CDP 验证纯鼠绘全约束草图挤出+选边圆角+删特征闭环 + `aether --live ui sketch` 协同测试全绿。

---

### Phase 21 · 专业二维工程图工作台（3 个 WP）

#### `WP-21.1` 🟢 原生曲线 2D 投影引擎、阶梯剖与局部放大视图
- **前置**：`WP-18.2`
- **写域**：`crates/aether-kernel/src/hlr_drafting.rs`。
- **动作**：支持原生 `ARC`/`ELLIPSE`/`SPLINE` 输出；一/三角投影切换；轴测图、全剖/半剖/阶梯剖/局部放大（Detail View）；中心线与简化螺纹线；多零件装配剖切交替角度剖面线；修复 `dedupe_curves`。
- **完成判据**：`dxf_has_native_arc_ellipse_spline`、`stepped_section_and_detail_view_valid`、`assembly_section_alternates_hatch_angles` 全绿。

#### `WP-21.2` 🟢 TNP 尺寸关联、GD&T 符号库与 GB/ISO/ANSI 图框/BOM
- **前置**：`WP-18.3`, `WP-21.1`
- **写域**：`crates/aether-kernel/src/hlr_drafting.rs`、`crates/aether-lang/src/tolerance.rs`。
- **动作**：`DimensionSeed` 绑定 `PersistentId`（参数编辑后精准重绑，不靠标量数值碰撞误配）；自动防重叠布局；支持线性/角度/倒角/沉孔/GD&T 特征控制框/ISO 公差带/粗糙度/焊接符号；A0–A4 GB/ISO/ANSI 图框与装配 BOM 明细表。
- **完成判据**：`drawing_dimensions_rebind_by_tnp_not_scalar_collision` 与 `gdt_roughness_title_block_and_bom_in_dxf_svg` 全绿。

#### `WP-21.3` 🟢 纯 Rust 矢量 PDF 1.4 导出 + UI 工程图工作台 + `aether ui drawing` 实时协同
- **前置**：`WP-19.2`, `WP-21.2`
- **写域**：`crates/aether-kernel/src/pdf_drawing.rs`（新）、`crates/aether-app/src/{routes/drawing.rs, cli/delivery.rs, cli/ui/drawing.rs}`、`apps/workbench-ui/src/features/drawing/**`（新）。
- **动作**：用 `Cargo.lock` 已有 `flate2` 实现零外部依赖矢量 PDF 1.4 导出（真线宽/虚线/曲线/文字/填充）；UI 新增交互 Drawing Mode（拖拽视图、改比例、点选边加 TNP 标注、改标题栏）；接通 **`aether --live ui drawing`** 与 **`export drawing_pdf`** 实时创建/调整视图并预览。
- **完成判据**：PDF 验证 `%PDF-1.4` 矢量实体与尺寸字面；CDP 与 CLI `--live ui drawing` 双通路闭环绿。

---

### Phase 22 · Class-A 自由曲面与多折弯钣金 / 管路全流程（3 个 WP）

#### `WP-22.1` 🟡 OCCT 自由曲面造型 C++ FFI 与 `.aether` 算子（Spike + 实现）
- **前置**：`WP-18.1`, `WP-20.3`
- **写域**：`crates/aether-kernel-occt/src/{surfacing_ffi.cpp, nurbs.rs, features.rs, lib.rs}`、`crates/aether-contracts/**`、`crates/aether-lang/src/{parser.rs, evaluator.rs}`。
- **动作**：1 轮 Spike 先验证已链接库编译与 3 用例，后全量实现：`MakePipeShell`（引导线扫掠/放样）、`MakeFilling`（N 边 G1/G2 补面）、`BRepAlgoAPI_Splitter`（SSI 曲面裁剪）、`MakeOffsetShape`/`MakeThickSolid`（曲面偏置加厚）、`BRepFilletAPI_MakeFillet` 变半径圆角、`BRepOffsetAPI_MakeDraft` 真曲面拔模、周期 NURBS；在 DSL 注册对应算子并激活 `surface` 块。
- **完成判据**：变半径圆角、N 边补面加厚水密、NURBS SSI 裁剪导 AP242 全绿。

#### `WP-22.2` 🟢 UI 曲面诊断着色器 & `aether ui style` 实时切换
- **前置**：`WP-18.2`, `WP-19.2`, `WP-22.1`
- **写域**：`apps/workbench-ui/src/features/{viewport/engine/Materials.ts, viewport/engine/ViewportEngine.ts, inspector/**}`、`crates/aether-render/src/gpu_offscreen.rs`、`crates/aether-app/src/cli/ui/style.rs`。
- **动作**：Three.js 编写 Zebra 条纹反射、高斯/平均曲率热力图（消费 OCCT `SLProps` 实测曲率）、拔模方向分色 GLSL `ShaderMaterial`；同步打通 `zebra_curvature.wgsl` `mode_curvature=1` 与 `ghost_boolean.wgsl`；接通 **`aether --live ui style zebra|curvature|draft`** 实时控制并回读连续性 G0/G1/G2 指标。
- **完成判据**：球面连续斑马纹 vs 折面断纹像素验证 + CLI `ui style` 实时生效全绿。

#### `WP-22.3` 🟡 多折弯精确钣金（OCCT 化）与三维管路闭环
- **前置**：`WP-19.2`, `WP-20.3`, `WP-22.1`
- **写域**：`crates/aether-assembly/src/{sheetmetal_3d.rs, sheetmetal_dxf.rs, routing_piping.rs}`、`crates/aether-lang/src/evaluator.rs`、`crates/aether-mcp/src/tools_sheetmetal.rs`、`crates/aether-app/src/{routes/sheetmetal.rs, cli/delivery.rs}`、`apps/workbench-ui/src/features/sheetmetal/**`（新）。
- **动作**：修复 `sheetmetal_3d.rs:84` `0|2` bug 并消除吞错 `if let Ok`；用 OCCT 柱面折弯带+棱柱构型实现多折弯链/斜接/释放槽/折弯冲孔/Hem 真 B-Rep（废除 7 段折面 loft），`unfold_to_flat_pattern` 输出带内孔与多折弯线真实 DXF；用 OCCT `MakePipeShell` 修复 `routing_piping.rs` 空心/实心弯管（加端盖与流形校验）；正式开放 `sheetmetal_*`/`unfold_dxf`/`route_tube_ybc` DSL 与 `export dxf` 通道（非钣金仍诚实拒绝 501）。
- **完成判据**：3 折弯含孔钣金盒 STEP `MANIFOLD` 与 DXF 展开长对照 DIN 6935 `< 1e-6`；`route_tube_ybc` 水密且体积误差 `< 1e-6`。

---

### Phase 23 · 专业装配工作台与通用机构运动学（3 个 WP）

#### `WP-23.1` 🟢 装配引擎 `AutoKernel` 化与产品级求解/BOM/干涉通道
- **前置**：`WP-18.3`, `WP-19.1`, `WP-20.3`
- **写域**：`crates/aether-assembly/src/assembly.rs`、`crates/aether-mcp/src/tools.rs`、`crates/aether-app/src/{routes/assembly.rs, cli/assembly.rs}`、`crates/aether-lang/src/{ast.rs, parser.rs}`。
- **动作**：`PartDecl` 支持 `rotation`/`grounded`/`standard`/`file`，`MateKindDecl` 扩至 7 种配合；重构 `assembly.rs` 摆脱 `&HybridGeometryKernel` 硬编码改走 `&dyn GeometryKernelTrait`/`AutoKernel`，填充 `local_triangles` 接入 `interference.rs`，集成 `dof_solver::solve_assembly` + `diagnose_dof` + `AssemblyTree` + AP242 `NAUO` 导出；在 `SessionHub` 暴露 `/api/assembly/*`、`/api/interference`、MCP `aether_solve_assembly_mates` 与 CLI `assembly` 子命令。
- **完成判据**：3 级子装配求解收敛（残差 `≤ 1e-6`）、`NAUO` STEP 往返与 0.5 mm 干涉检出全绿。

#### `WP-23.2` 🟢 通用机构运动学升级、标准件统一与 W10 工具同步
- **前置**：`WP-23.1`
- **写域**：`crates/aether-assembly/src/{kinematics.rs, mechanism.rs}`、`crates/aether-mcp/src/{tools.rs, catalog.rs, Cargo.toml, server.rs}`（并按模块拆分 `tools_sheetmetal.rs`/`tools_fea.rs` 接口）。
- **动作**：用通用 `mechanism.rs` + `dof_solver` 步进求解替换 `kinematics.rs` 写死的曲柄滑块；`aether-mcp` 接入 `aether-standards` 统一 63+ 标准件目录；解除 `server.rs:221`/`tools.rs:4787` 写死 30 工具的数量锁；同步启用前端 `inspect.interference` 与能力清单分组（UI 清单同步交 `Lead` 在 Wave 6 合并收口或 `WP-23.3`）。
- **完成判据**：4 连杆/齿轮啮合机构无硬编码运动学求解 + 防撞扫掠包络通过；MCP 工具与标准件目录对齐。

#### `WP-23.3` 🟢 UI 装配工作台 + `aether ui assembly` 实时控制
- **前置**：`WP-19.2`, `WP-23.2`
- **写域**：`apps/workbench-ui/src/features/assembly/**`（新）、`crates/aether-app/src/cli/ui/assembly.rs`。
- **动作**：多级装配树、3D 面/轴交互加 Mate 配合、DOF 剩余自由度拖拽测试、冲突过约束红框提醒、实时 BOM 表、碰撞高亮、爆炸图滑块、机构运动播放器；接入 **`aether --live ui assembly`**（CLI 可实时展开爆炸图/播放机构/高亮干涉件）。
- **完成判据**：CDP 与 CLI `--live` 联调装配插入、求解、爆炸图滑块与干涉高亮闭环通过。

---

### Phase 24 · 通用 B-Rep 四面体网格与结构/热/模态/接触 FEA（5 个 WP，严格止损）

#### `WP-24.1` 🟢 通用 CSR 矩阵、稳态/瞬态热分析与 TNP 面边界条件
- **前置**：`WP-18.3`
- **写域**：`crates/aether-fea/src/{fem/assembly.rs, fem/solve.rs, fem/thermal.rs, fem/mod.rs}`。
- **动作**：升级 `BlockSparseMatrix` 为泛化 `1x1`/`3x3` CSR；用 TNP `PersistentId` 替换 `Plane` 无限平面边界条件；新增稳态/瞬态热传导与单向热-结构热应力耦合（异步作业入队由 `WP-19.1` 的 `jobs.rs` 承接）。
- **完成判据**：稳态/瞬态热解析误差 `< 0.5%`、热膨胀误差 `< 1e-6`。

#### `WP-24.2` 🟠（Online `crates.io`）稀疏直接 `LDLT` + 模态分析 + C3D10 曲面中节点投影
- **前置**：`WP-24.1`
- **在线依赖与止损**：从 `crates.io` 拉取 MIT `faer` 稀疏 `LDLT`（离线备选：纯 Rust AMD+稀疏 LDLT 模块）。
- **写域**：`Cargo.toml`、`Cargo.lock`、`crates/aether-fea/src/{fem/solve.rs, fem/modal.rs, mesher/snap.rs}`。
- **动作**：引入稀疏直接 `LDLT`；实现一致质量矩阵 `[M]` + Shift-and-Invert Lanczos 提取前 N 阶固有频率/振型；实现 C3D10 二次单元边中节点向真实 CAD 曲面投影（带负 Jacobian 检查回退）。
- **完成判据**：悬臂梁前 4 阶模态频率对比 Euler-Bernoulli 误差 **≤ 1.5%**。

#### `WP-24.3` 🟠（Spike + Time-box）MIT 纯 Rust 通用 3D B-Rep 四面体网格剖分器
- **前置**：`WP-18.1`, `WP-24.2`
- **在线依赖**：`robust`（Shewchuk 精确谓词，MIT）+ `parry3d`（BVH，Apache-2.0/MIT），或等效纯 Rust 实现。
- **写域**：`crates/aether-fea/src/mesher/**`、`Cargo.toml`、`Cargo.lock`。
- **动作与止损**：1 轮 Spike 先验证「OCCT `BRepMesh` 特征边提取 + 八叉树/BCC 背景四面体网格 + `orient3d` 精确剖切（类 fTetWild） + 表面/棱边贴合 + Jacobian 优化」（避开纯 CDT 在 OCCT 圆角窄条面的死锁）；2 轮内若复杂圆角单元质量未达标则显式触发降级/细化告警，不产出坏雅可比假解。
- **完成判据**：带 **R3 圆角 + 孔 + 筋的非棱柱L型支架**直接剖出全正 Jacobian 四面体，静力位移/应力对比参考解误差 **≤ 2.5%**。

#### `WP-24.4` 🟢 二进制结果流 v2、GPU/Three.js 云图 + UI FEA 工作台 + `aether ui fea`
- **前置**：`WP-19.1`, `WP-19.2`, `WP-22.2`, `WP-24.1`, `WP-24.2`
- **写域**：`crates/aether-app/src/{commands.rs, routes/fea.rs, cli/ui/fea.rs}`、`crates/aether-mcp/src/tools_fea.rs`、`apps/workbench-ui/src/features/fea/**`（新）、`apps/workbench-ui/src/api/backendClient.ts`。
- **动作**：扩展 `BinaryMeshPacketHeader` `version: 2` 传输变形与标量云图场；新增 `aether_run_brep_fea`（保留旧 `aether_run_fast_fea_static` 包围盒标注不混淆）；UI 新增 FEA 工作台（材料库、面选约束/载荷、云图标尺、模态动画）；接通 **`aether --live ui fea`** 实时展示云图与安全系数，并发求解期间 `/api/health < 5 ms`。
- **完成判据**：选孔面固定→加载→异步求解→v2 流解包→UI 渲染云图与安全系数（CLI/UI 双通）全绿；并发健康检查 `< 5 ms`。

#### `WP-24.5` 🟠（Time-box）多体装配 Tie 绑定与无摩擦单侧惩罚接触
- **前置**：`WP-23.1`, `WP-24.3`
- **写域**：`crates/aether-fea/src/{mesher/, fem/contact.rs}`。
- **动作**：支持多体各自体网格化、面-面 Tie 绑定与基础无摩擦单侧惩罚接触（Active-set Newton）；大变形与摩擦滑移列为 `v1.1` 后续。
- **完成判据**：两接触块压紧算例残差收敛 `< 1e-6`，分离侧零拉应力。

---

### Phase 25 · 安全加固、跨平台 Windows+OCCT CI 与 `v1.0.0` 发布（1 个终极收口 WP）

#### `WP-25.1` 🟢 Fuzzing + 安全审计 + 托管 Windows OCCT CI + 全链路 `CLI↔原生GUI` 终极验收
- **前置**：`WP-18.5`, `WP-19.3`, `WP-20.4`, `WP-21.3`, `WP-22.3`, `WP-23.3`, `WP-24.4`, `WP-24.5`
- **写域**：`fuzz/**`（新）、`crates/aether-app/src/server.rs`、`.github/workflows/ci.yml`、`docs/**`、`README.md`、`CHANGELOG.md`。
- **动作**：对 Parser / STEP / DXF / IGES / HTTP 接入 `cargo-fuzz` 百万次零崩溃门；加固本地 Session Token 防 CSRF；把 Windows+OCCT 全量套件接入 CI；执行 `v1.0.0` 签名打包，并运行 **端到端人机协同自动化验收脚本**（原生窗口启动 → `aether --live ui stage sketch` 建草图挤出 → 模拟人工在 GUI 选边 → `aether --live ui state` 读取 `persistent_id` 并圆角 → GUI `Ctrl+Z` 撤销 CLI 编辑 → `aether --live ui style zebra` → `aether --live ui stage drawing` 导出多页矢量 PDF → 装配与 FEA 云图显示）。

---

## 4. Subagent 并行波次调度表（8 波 · 严格前置闭环与写域互斥）

> **说明**：同波次内所有写域互斥的 WP **可全量同时并发派发（不设人为并发人数上限，按任务图实际需求弹性并行）**；各并发 Subagent 必须使用独立 `git worktree`（`.worktrees/<wp-id>`）+ 独立 `CARGO_TARGET_DIR=G:/newcad/target/wt/<wp-id>` 隔离构建产物。凡涉及共享总表/注册入口（`routes/mod.rs`、`cli/ui/mod.rs`、`commands/catalog.ts`、`PanelHost.tsx`），各 Subagent 仅编写各自模块化子文件，由 **Lead Agent 在每波合入收口阶段统一接入并跑全套门禁**，彻底消除多 Agent 抢同一总线的 Git 冲突。

| 波次 | 并发 Subagent 分配 | 写域互斥与前置核对 | 收尾合入硬门 |
|---|---|---|---|
| **Wave 1** | **A**: `WP-18.1`（`aether-kernel-occt/{build,Cargo,analysis_*}` + `wp_i8_gear.rs:28`）<br>**B**: `WP-18.4`（`aether-kernel/src/*` + `occt/features.rs` + `server.rs`）<br>**C**: `WP-20.1`（`aether-math/sketch_solver.rs`） | 无前置；`A/B` 在 `aether-kernel-occt` 与 `aether-kernel` 内均为**文件级零交集**（先合入 `A` 的 `build.rs` 后复测 `B` 的 OCCT 并行切割）✅ | `fmt` + `clippy` + 三构建 `cargo test -j 1` + `cargo test -p aether-app --test spec_parameterization_eval` 82 件零回归 |
| **Wave 2** | **D**: `WP-18.2`（`contracts` + `kernel` + `mcp` + `aether-app`）<br>**E**: `WP-20.2`（纯 `aether-lang` 草图修复与 `solve_sketch_json`） | `18.1` 与 `20.1` 已在 Wave 1 合入；`D/E` 跨 crate 零交集 ✅ | 带圆角件全出 `drawing_svg`/`igs`/`section`/`measure --faces` + 草图环状挤出/拒过约束测试绿 |
| **Wave 3** | **F**: `WP-18.3`（`contracts` + `persistent_id/auto_kernel` + `occt/metrics` + `decompiler`）<br>**G**: `WP-20.3`（纯 `aether-lang` AST 重写器 + DSLv2）<br>**H**: `WP-21.1`（`aether-kernel/src/hlr_drafting.rs`） | `18.2` 与 `20.2` 已合入；`F` 与 `H` 在 `aether-kernel` 内**文件级零交集**，`G` 独享 `aether-lang` ✅ | TNP 重绑定 + `aag.rs` 真体积/面积 + `AST` 无损增删改 + 原生弧/样条/阶梯剖测试绿 |
| **Wave 4** | **I**: `WP-19.1`（`aether-app` `SessionHub`/`jobs.rs`/SSE/Ack/`--live`/`ui`/`edit` + `cli_parity.json`）<br>**J**: `WP-21.2`（`hlr_drafting` TNP 标注 + `aether-lang/tolerance.rs`）<br>**K**: `WP-22.1`（`occt/surfacing_ffi` Spike+实现 + `contracts` + `aether-lang/{parser,evaluator}`）<br>**L**: `WP-24.1`（`aether-fea` CSR + 热分析 + TNP 面载荷） | `18.2/18.3/20.3/21.1` 全部已合入！`J` 与 `K` 在 `aether-lang` 内**文件级零交集**（`tolerance.rs` vs `parser/evaluator`）；`I/L` 独享 `aether-app`/`aether-fea` ✅ | `SessionHub` SSE+Ack+`--live`+`ui undo` + `/api/sketch/solve` + `/api/edit` + 自由曲面 FFI + 热分析误差 `< 0.5%` |
| **Wave 5** | **M**: `WP-19.2`（独享 `apps/workbench-ui/src/**` 建 `sessionBridge`/多标签/Live CLI/修断层）<br>**N**: `WP-23.1`（`aether-assembly` + `aether-lang/{ast,parser}` + `mcp/tools` + `routes/assembly.rs` + `cli/assembly.rs`）<br>**O**: `WP-24.2 + WP-24.3`（根 `Cargo.{toml,lock}` + `aether-fea/{solve,modal,mesher}`） | `19.1/21.2/22.1/24.1` 已合入！`M` 独享前端，`N` 独享装配与 `mcp`/`lang`，`O` 独享 `Cargo.lock` 与 `fea` ✅ | 前端 `pipeline.sh` + CDP 验证 SSE/CLI 控屏 + 3 级子装配收敛 + 模态 `≤ 1.5%` + 非棱柱体四面体网格 |
| **Wave 6** | **P**: `WP-19.3`（`desktop-tauri/` + 根 `Cargo.{toml,lock}` + 安装器）<br>**Q**: `WP-20.4`（`ui/features/{sketch,modeling,standards,tree}` + `cli/ui/sketch.rs`）<br>**R**: `WP-21.3`（`pdf_drawing.rs` + `routes/drawing` + `cli/{delivery,ui/drawing}` + `ui/features/drawing`）<br>**S**: `WP-22.2`（`ui/features/{viewport/engine,inspector}` + `aether-render` + `cli/ui/style.rs`）<br>**T**: `WP-23.2`（`aether-assembly/{kinematics,mechanism}` + `aether-mcp` + 拆分扩展位）<br>**U**: `WP-24.5`（`aether-fea/{mesher,fem/contact.rs}`） | `19.2/23.1/24.3` 已合入！仅 `P` 动根 `Cargo.lock`（`T` 仅动 `aether-mcp/Cargo.toml`）；前后端全按功能子目录隔离；Lead 合入 `catalog.ts`/`PanelHost`/`routes/mod.rs`/`cli/ui/mod.rs` ✅ | Tauri 原生桌面壳 + 纯鼠绘 2D 草图 + 矢量 PDF + Zebra/曲率 + 通用机构 + 多体接触全绿 |
| **Wave 7** | **V**: `WP-22.3`（`assembly/{sheetmetal,routing}` + `lang/evaluator` + `mcp/tools_sheetmetal` + `routes/sheetmetal` + `cli/delivery` + `ui/features/sheetmetal`）<br>**W**: `WP-23.3`（`ui/features/assembly` + `cli/ui/assembly.rs`）<br>**X**: `WP-24.4`（`routes/fea` + `commands.rs` + `cli/ui/fea` + `mcp/tools_fea` + `ui/{api/backendClient,features/fea}`）<br>**Y**: `WP-18.5`（`tools/gate_s` + `kernel/{exact_features,brep,step_io}` + `routes/eval` + `CAPABILITY_SCOPE.md`） | `19.2/20.4/22.2/23.2/24.2` 已合入！`V/W/X/Y` 在 `mcp/tools_*`、`app/routes/*`、`ui/features/*`、内核/装配间**完全文件级互斥** ✅ | 多折弯钣金 DIN 6935 `< 1e-6` + UI 装配/FEA 云图双通 + **Gate-S 两构建 S 类 lie = 0**、`S1/S8` 解禁 |
| **Wave 8** | **Z**: `WP-25.1`（Fuzzing + CSRF Token + Windows OCCT CI + 全链路 `CLI↔原生GUI` 验收 + `v1.0.0` 发布） | 全部前置均已收口，独享整仓 ✅ | 五大门禁全绿 + `v1.0.0` 签名发布 |

---

## 5. Subagent 标准化任务书与独立审查手册（直接复制派单）

### 5.1 实现 Subagent 任务书模板

```text
你是实现代理 <agent-id>，只负责执行演进计划中的 <WP-ID>（做完即停，严禁越界）。

1. 只读背景：读取计划 §0 仓库硬边界与 <WP-ID> 指定的上下文文件；同时遵守 `docs/NEXT_ROUND_PLAN_V3.md` §5 红线。
2. 写域白名单：先建立独立工作树 `git worktree add G:/newcad/.worktrees/<wp-id> -b task/<wp-id> master`；你只允许修改以下文件：
   <精确列出该 WP 写域>
   越域改动（包括“顺手修”别的模块或放宽既有测试）一律判废！
3. 环境约束：
   - 私有编译目录：`CARGO_TARGET_DIR=G:/newcad/target/wt/<WP-ID>`，`cargo -j 1`，测试 `RUST_TEST_THREADS=1`；
   - 设置 `OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；
   - 禁止修改或删改 `apps/workbench-ui/node_modules`，禁止在未声明 🟠 ONLINE-GATED 许可时新增依赖；禁止直接提交到 `master`（只提交到 `task/<wp-id>`）。
   - 若该 WP 涉及 UI 或 SessionHub：必须同步把新增命令/状态注册到 `SessionHub`/`uiBridge` 与 `aether ui`，确保表层 GUI 可被 CLI 实时操控与回读！
4. 施工闭环：
   (a) 先写该 WP 的失败验收测试（Proven-Red），在基线跑红并落盘 `docs/evidence/waves/<WP-ID>/proven_red.json`；
   (b) 实现功能代码（禁止静默回退、包围盒冒充、写死假常量）；
   (c) 运行 `cargo fmt --all -- --check`、`cargo clippy -j 1 -p <crate> --all-targets -- -D warnings` 及 `--no-default-features` 验证；若改 UI，跑 `tsc --noEmit`、`vitest run` 与 `tools/ui_gate/pipeline.sh`；
   (d) 按五段模板撰写 `docs/evidence/waves/<WP-ID>/REPORT.md`（必须包含 `fixed / resolved / not_covered` 三数）。
5. 汇报：向 Lead 提交 ≤ 25 行实测结果摘要，不得自称“审查通过”。
```

### 5.2 独立无记忆审查 Subagent 任务书模板

```text
你是独立无记忆审查代理，只认代码、`git diff` 与现场命令行实测结果，请审查 <WP-ID>：

1. 白名单与红线审计：运行 `git diff --stat <base>..HEAD` 确认未越出 <WP-ID> 写域、未删改/跳过/放宽任何既有断言或容差。
2. 破坏性验证：核实 `proven_red.json` 中的用例确实指向核心逻辑（必要时临时注释核心实现复跑，确认用例会红再还原）；确认报错通道诚实显式返回错误码/原因，无假成功。
3. 现场复跑与实时操控验证：
   - 隔离目录重跑 <WP-ID> 全部判据测试 + `--no-default-features` + `clippy -D warnings`；
   - 若涉及 GUI/SessionHub：实测跑通 `aether --live ui` 指令驱动表层 UI 并确认回执与状态镜像一致（以及 `tools/ui_audit/cdp.mjs` 真实点击 `hitsSelf=true`）。
4. 签发 `docs/evidence/waves/<WP-ID>/REVIEW.md`（可信 / 有条件可信+阻塞清单 / 不可信退回）。
```

### 5.3 给总控 Lead Agent 的启动 Prompt

```text
你是 AETHER-CAD v1.0.0 演进总控 Lead Agent。请先完整阅读 `docs/PHASE18_25_LEAD_HANDOVER.md`、`docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md` 与 `docs/PROJECT_STATUS_20261212.md`。
按 §4 Wave 1 → Wave 8 顺序推进：
- 每波按实际任务需求**全量同时并发派发**同波所有 WP（不设人为代理数量上限，严格通过 `.worktrees/<wp-id>` + `target/wt/<wp-id>` + 互斥写域隔离；总表路由与菜单注册由你在每波合并阶段统一收口）；
- 每个 WP 必须经「实现 Subagent → 独立无记忆审查 Subagent 签署 REVIEW.md」两阶段闭环，未获「可信」绝不合入主干；
- 每波合并后你必须亲自运行：`RUST_TEST_THREADS=1` 三构建门禁（`tools/lead_gate/gates.sh`）、`tools/fsec_gate.sh --full`（确保 FSEC 861 实例 `P0=P1=P2=0` 零退化）、（若触 UI）`tools/ui_gate/pipeline.sh` + `tools/ui_audit/verify_final.sh`，以及 `tools/docs_gate/update_test_counts.py` + `gen.py` + `check.py`。
现在请先核查仓库基线干净状态，并立即派发 Wave 1（`WP-18.1`、`WP-18.4`、`WP-20.1`）三个并行 Subagent。
```
