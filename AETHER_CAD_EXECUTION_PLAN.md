# AETHER-CAD 下一阶段执行版作战计划（Execution Plan）

> **制定日期**：2026-12-02
> **关系**：本文件**取代** `AETHER_CAD_NEXT_PHASE_PLAN.md` 作为交给新会话的执行依据；原计划保留作为技术背景（其技术前提已由我逐条核对源码，见 §1.3）。
> **交给谁**：一个全新对话中的 Lead Agent，以 **Team + subagent** 方式执行。
> **基线**：`master` @ `12573c1`，工作树干净（仅 `AETHER_CAD_NEXT_PHASE_PLAN.md` 未跟踪）。
> **前置阅读**：`AETHER_CAD_WORK_REPORT.md`（现状与实测数据）、`AETHER_CAD_DEEP_ANALYSIS.md`（问题根源）、`AETHER_CAD_REMEDIATION_REPORT.md`（已完成项）。

---

## 0. 评估结论：原计划"能不能直接落地"

### 0.1 结论
**技术前提 100% 准确，任务粒度与交付结构不足以直接落地。** 原计划是一份优秀的"技术路线"（每个子项都给了文件行号、做法、验收阈值），但它把**工程硬化**（可确定完成）、**实验性内核研究**（不可确定完成）、**外部实机依赖**（CATIA）混在同一张"全部完成"的清单里，交给一个 session 执行会出现三类失败：

1. **研究项做不完** → 被时间压力逼成造假（这正是本次整改刚消灭的问题）；
2. **写作用域冲突** → 多个 subagent 同时改 `aether-app` / `aether-kernel` 同一批文件；
3. **验收自相矛盾** → 最终门禁 `FACETED_BREP ≤ 10/82` 依赖 Phase 13 成功，若 Phase 13 只完成一半，整个交付被判失败。

### 0.2 可行性分级（按原计划子项实测判断）
| 原计划子项 | 可行性 | 依据 |
|---|---|---|
| P9.2 全栈 CI（Rust+前端+Python） | ✅ **确定可完成** | 纯配置，本地命令已验证全绿 |
| P9.1 `18_Rear_Upright_LH` 水密根治 | ⚠️ **中等风险** | 根因是假设（共面 sliver），需先诊断；可能牵出 BSP 焊接通病 |
| P9.2 测试耗时 -40% | ⚠️ **目标过硬** | debug 全套 ~250 s，其中 chassis 188 s；-40% 取决于能否拆分缓存 |
| P10.1 CATIA 实机复测 | ✅ **可完成**（有前提） | 本机 CATIA V5-6R2022 SP6 运行中，COM 已验证可连（见 §1.2）；必须用专用 venv python |
| P10.2 82 件体积基准库 | ✅ **可完成** | 但基准必须在**几何稳定后**采集（原计划顺序有缺陷，见 §2.1） |
| P11.1 二进制网格接管 | ✅ **可完成** | 客户端/解包器已实现并测试，只差接线 |
| P11.2 Mock 剥离 | ✅ **可完成** | 动态 import + Vite alias，工作量小 |
| P11.3 锚点通道 | ✅ **可完成** | 新增 HTTP 路由 + 状态字段 |
| P12.1 DSL 跨实体引用 | ⚠️ **中等风险** | 需改求值器核心，有连锁影响；设计已在原计划给出 |
| P12.2 深度参数化 | ✅ **可完成** | 机械性工作，量大但确定 |
| P13.1 Exact-First + 多轴解析布尔 | ❌ **一个 session 内不可保证** | 等价于重写布尔器的曲面求交与面分裂；25→≤10 是研究目标 |
| P13.2 真滚球变半径圆角 | ❌ **一个 session 内不可保证** | 需要 UV 裁剪缝合 + 角隅 blend，属独立课题 |
| P13.3 通用 B-Rep 抽壳 | ❌ **一个 session 内不可保证** | 通用偏置+自交消除，独立课题 |
| P13.4 SDF Surface Nets | ✅ **可完成** | 算法确定、范围封闭、验收客观 |
| P14.1 wgpu 离屏管线 | ⚠️ **中等风险** | wgpu 30 可用（crates.io 可达、本地有缓存）；D3D12 WARP 可做无显卡回退；需处理 naga 版本并存 |

### 0.3 因此本执行版做了 6 处结构性改写
1. 把 Phase 13 拆成 **13a 可完成（Surface Nets）/ 13b 可完成（Exact-First 管道化）/ 13c 时间盒研究（多轴解析布尔、滚球、抽壳）**，研究项有明确"停损线"；
2. 交付改为 **M1/M2/M3/M4 四级 Definition of Done**，任何一级完成都可交付，不搞 all-or-nothing；
3. Phase 10 的基准采集改为**双阶段**（M2 采"修复前基准"→ M4 复测更新），避免被 Phase 13 改动作废；
4. 补全部环境事实与阻塞点（CATIA venv、Python 三套、cargo PATH、机器状态）；
5. 补 **subagent 编排表**（任务 ID、写作用域、依赖、并行波次、提交规则），让 Lead 可直接分派；
6. 补 **停损与反造假规则**（时间盒、降级即记录、绝不放宽断言）。

---

## 1. 环境与基线（新会话必须先用 5 分钟核对这一节）

### 1.1 工具链（已实测）
| 用途 | 路径 / 命令 | 备注 |
|---|---|---|
| Rust | `export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"` | rustc/cargo **1.99.0**；不设 PATH 会 command not found |
| 全量测试 | `cargo test --workspace --no-fail-fast` | 实测 **118 passed / 0 failed**，debug 约 **4–5 min**（chassis 188 s） |
| 静态检查 | `cargo fmt --all -- --check` / `cargo clippy --workspace --all-targets -- -D warnings` | 当前均通过 |
| 前端 | `NODE=C:\Users\zsfzr\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\node\bin\node.exe`<br>`PNPM=...\dependencies\pnpm\bin\pnpm.cjs`<br>`"$NODE" "$PNPM" --dir /g/newcad/apps/workbench-ui test` | Node 24、pnpm 11.28.5；**`npm` 不在 PATH**；45 tests |
| DSH 内置 Python | `C:\Users\zsfzr\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe` | **无 win32com**；只用于普通脚本 |
| 系统 Python | `C:\Users\zsfzr\AppData\Local\Programs\Python\Python312\python.exe` | **有 win32com** |
| CATIA 专用 Python | `G:\tools\catia-v5-mcp-server\.venv\Scripts\python.exe` | **官方指定唯一能稳定连 CATIA 的 python（3.12.10）** |
| 网络 | crates.io / npm registry 均可达 | wgpu 最新 30.0.2；本地已缓存 4 个 wgpu crate |

### 1.2 CATIA 现状（Phase 10 的关键前提，已实测）
- CATIA **V5-6R2022 SP6 中文版**，路径 `G:\Program Files\Dassault Systemes\B32\win_b64\code\bin\CNEXT.exe`，**当前进程正在运行**（多个 `CNEXT.exe`）。
- COM 连通性已实测：`Dispatch('CATIA.Application')` → `Documents.Count = 0`、`SystemService.Name = CATIASystemService0`。
- **硬规则（来自 `G:\catia\AGENTS.md`）**：
  1. **永远不要对已在运行的 CATIA 调 `Quit()`**；
  2. 中文版拓扑搜索只认本地化类型名（`拓扑.边线`/`拓扑.面`），英文会 E_FAIL —— 本阶段脚本只用 `Documents.Open/Close` 与 `Selection`，不受影响；
  3. `SaveAs` 只认反斜杠；`export`/`screenshot` 不受影响；
  4. 同一时刻只允许一个客户端动模型。
- 现有脚本 `scripts/catia_import_{porsche911,turbofan,chassis}.py` 使用 `Dispatch` + `app.Visible = True`，**必须用 CATIA venv python 运行**，否则 `import win32com` 直接失败（这是原计划 P10.1 命令里没写的阻塞点）。
- 单件导入约 1.5–3.5 s（历史报告数据），82 件 + 3 个总装预计 **20–40 min**；运行期间不要并行跑其它 CATIA 客户端。

### 1.3 原计划技术前提核对结果（全部属实，可直接依赖）
| 原计划断言 | 核对结果 |
|---|---|
| `brep.rs:1284 boolean_brep_fast` 先跑 BSP 再把 exact 当徽章 | ✅ 属实：`boolean_brep_bsp` 在 1291 行先执行，exact 仅在 1292–1300 行"挂载" |
| `healing.rs:172` 丢弃滚球结果 | ✅ 属实：`let _ = RollingBallFilletSolver::solve_variable_radius_fillet(...)` |
| `sdf.rs:45 generate_lattice_infill_mesh` 是体素方块 | ✅ 属实：`neighbor_outside` 六邻域阶梯面 |
| `evaluator.rs:119 EvalVal` 无 Solid 变体 | ✅ 属实：仅 Scalar/Vec3/Text/Selector |
| `server.rs:81 /api/snapshot/:i/binary` 用 `unwrap_or(0)` | ✅ 属实：非数字索引静默落到第 0 步 |
| `aether-render` 无 wgpu | ✅ 属实：仅 `naga 0.19` 做 WGSL 校验 |
| `exact_boolean.rs:90-93` 种子网格硬编码 `u=iu*1.2, v=iv*10.0` | ✅ 属实（±几行） |
| 当前 `FACETED_BREP` 25/82、118 Rust 测试、45 前端测试 | ✅ 已由 Lead 独立复跑确认 |

---

## 2. 对原计划的 9 处必要修正（执行时必须遵守）

1. **Phase 10 命令修正**：`python scripts/catia_import_*.py` → 必须用
   `executable = G:\tools\catia-v5-mcp-server\.venv\Scripts\python.exe`；
   并在脚本外层加 **per-part 超时（≤ 90 s）**，单个零件失败只记录不中断整轮。
2. **基准采集顺序修正**：`catia_volume_baselines.json` 分两次生成——
   **M2 采集（修复前基准，含 25 件 FACETED 的当前体积）**；**M4 在 Phase 13 完成后复跑 CATIA 并更新为最终基准**。M2 的基线只用于"回归不漂移"，不得作为 Phase 13 的验收门槛。
3. **`FACETED_BREP ≤ 10/82` 降级为拉伸目标（stretch）**：M3 门禁改为
   "`FACETED_BREP` 不增加（≤25）且至少 2 个子项可证明降级原因分类"；只有 M4 冲刺才追求 ≤10。
4. **P9.2 测试耗时目标放宽**：从"全量 -40%"改为
   "**chassis_boundary_eval ≤ 90 s（约 -50% 单点），全量 ≤ 180 s**；若达不到，必须给出 profiling 证据并把长测拆到 `--release` 专用 job"。
5. **P11.2 的 `>= 48` 项测试**改为 "现有 45 项全绿 + 新增 ≥ 3 项针对二进制/动态 mock 的测试"（不凑数）。
6. **P14.1 增加 naga 版本说明**：仓库固定 `naga 0.19`，wgpu 30 自带新版 naga；两者可共存但**不得替换仓库现有 naga 用法**，新增的 wgpu 依赖里不要再 `use` 仓库 naga 类型。
7. **新增 P0 任务：提交当前未跟踪文件**（`AETHER_CAD_NEXT_PHASE_PLAN.md`、本计划），保证新会话从干净树开始。
8. **新增"每个研究项必须先写失败测试"的硬规则**（原计划 §3.2 已有，但补上"若无法写出在旧代码上失败的测试，则该子项不得开工"）。
9. **新增"证据落盘"要求**：每个任务的验收输出必须落盘到 `docs/evidence/<task_id>.log`（或直接贴进阶段报告），禁止只口头声明。

---

## 3. 任务分解（Lead 直接照此建 team task board）

> 约定：`[M1]` 必达、`[M2]` 应达、`[M3]` 加分、`[R]` 研究项（时间盒，允许失败但必须留证）。
> 写作用域互斥；同一 scope 的任何时刻只能有一个 owner。

| ID | 阶段 | 任务 | 写作用域 | 依赖 | 预估 | 交付等级 |
|---|---|---|---|---|---|---|
| T0.1 | 基线 | 提交未跟踪计划文件、`scripts/__pycache__` 清理、确认 HEAD 干净 | 根目录/`scripts/` | — | 10 min | M1 |
| T0.2 | 基线 | 环境自检脚本 `scripts/env_selfcheck.sh`：cargo/fmt/clippy/前端/CATIA COM/测试计数 | `scripts/` | T0.1 | 20 min | M1 |
| T9.1 | Phase 9 | **水密根治**：新增 `diagnose_triangle_mesh_open_edges`，定位 `18_Rear_Upright_LH` 3 条开边（打印坐标+provenance），修内核焊接/共面鲁棒性；全 82 件把 `Watertight warning` 升级为断言 | `crates/aether-kernel/src/{brep,healing}.rs`、`crates/aether-app/src/chassis.rs` | T0.2 | 2–4 h（含诊断 spike ≤45 min） | M1 |
| T9.2 | Phase 9 | **全栈 CI**：`.github/workflows/ci.yml` 增 `frontend-check`（pnpm frozen lockfile、tsc、vitest、vite build，Node 20）与 `scripts-check`（py_compile + 审计单测） | `.github/workflows/` | T0.1 | 40 min | M1 |
| T9.3 | Phase 9 | **测试降耗**：拆分/缓存 `chassis_boundary_eval`，目标 ≤90 s；拆出 `--release` 专用长测 | `crates/aether-app/tests/` | T9.1 | 1–2 h | M2 |
| T10.1 | Phase 10 | **CATIA 实机复测**：venv python 跑三脚本，per-part 超时，产出新 `catia_import_report.json` + 截图 | `scripts/`、`exports/`（gitignored） | T9.1（几何稳定） | 1–2 h（多为等待） | M2 |
| T10.2 | Phase 10 | **82 件基准库**：生成 `crates/aether-app/tests/fixtures/catia_volume_baselines.json` + 回归测试 | `crates/aether-app/tests/`、`crates/aether-app/src/` | T10.1 | 1.5 h | M2 |
| T11.1a | Phase 11 | 后端：`/api/snapshot/:i/binary` 严格索引（非法→404）、`include_mesh:false` 轻量快照 | `crates/aether-app/src/{server,commands}.rs` | T9.1 | 40 min | M1 |
| T11.1b | Phase 11 | 前端：`cadStore.activeDecodedMesh` + `loadBinaryMeshForStep` + `Viewport3D` 用 Float32Array/Uint32Array + ghost | `apps/workbench-ui/src/` | T11.1a | 1.5 h | M1 |
| T11.2 | Phase 11 | Mock 动态 import 剥离（`VITE_USE_MOCK` 分支 + Vite alias），生产包零 `MOCK_` 字符串 | `apps/workbench-ui/src/`、`apps/workbench-ui/vite.config.ts` | T11.1b | 45 min | M1 |
| T11.3 | Phase 11 | 锚点通道：`AetherMcpServerState.spatial_anchors` + `POST/GET /api/anchors` + UI 同步 | `crates/aether-mcp/src/`、`crates/aether-app/src/server.rs`、`apps/workbench-ui/src/` | T11.1a | 1.5 h | M2 |
| T12.1 | Phase 12 | DSL 跨实体：`EvalVal::Solid(u64)`、`solid_env`、`Expr::Ident` 查实体、hash 级联失效、三类布尔调度 | `crates/aether-lang/src/` | —（与 app 无关，可并行） | 2–3 h | M2 |
| T12.2 | Phase 12 | 三大 `Spec` 二级参数 + `validate()` + 参数回归测试 | `crates/aether-app/src/{chassis,porsche911,turbofan_engine}.rs`、`crates/aether-app/tests/` | T9.1、T10.2 | 2–3 h | M2 |
| T13a | Phase 13 | **SDF Surface Nets**：`eval_brep_mesh_sdf`（BVH 三角最近点+射线符号）+ 共享顶点等值面抽取 | `crates/aether-kernel/src/sdf.rs` + 测试 | — | 2–3 h | M2 |
| T13b | Phase 13 | **Exact-First 管道化**：`boolean_brep_fast` 优先 exact、成功则网格/体积同源、失败显式 `exact_brep=None` 降级 + 诊断码 | `crates/aether-kernel/src/{brep,exact_boolean}.rs` | T9.1 | 2–4 h | M2 |
| T13c | Phase 13 | **[R] 多轴解析布尔**：Box∪Cylinder、正交/斜交 Cylinder 减、平面-锥/环 NURBS 裁剪；目标 25→≤18 件 FACETED | `crates/aether-kernel/src/exact_boolean.rs` | T13b | 时间盒 4 h | M3（允许部分） |
| T13d | Phase 13 | **[R] 滚球圆角**：先消除 `let _ =`，实现 `RollingBallFilletPatch` 与 UV 裁剪缝合的最小闭环（长方体棱边等半径） | `crates/aether-kernel/src/{healing,ssi_fillet}.rs` | T13b | 时间盒 3 h | M3（允许部分） |
| T13e | Phase 13 | **[R] 通用抽壳**：解析面偏置（Plane/Cylinder/Sphere）最小闭环，斜切台/圆柱壳 | `crates/aether-kernel/src/healing.rs` | T13b | 时间盒 3 h | M3（允许部分） |
| T14.1 | Phase 14 | wgpu 离屏渲染 3 个 WGSL + `renderer_backend` 标记 + WARP 回退 | `crates/aether-render/`、根 `Cargo.toml` | — | 2–4 h | M3 |
| T14.2 | Phase 14 | 最终重建 + CATIA 复测 + 文档封版 + 阶段验收报告 | 根文档、`exports/` | 全部 | 1.5 h | M4 |

**依赖图（简化）**
```
T0.1 → T0.2
T0.2 → T9.1 → T9.3 → T10.1 → T10.2
T9.1 → T11.1a → T11.1b → T11.2 ；T11.1a → T11.3
T12.1（独立）
T9.1 → T12.2（依赖 T10.2 基准）
T13a（独立）→ T13b → T13c/d/e
T14.1（独立）
```

---

## 4. Subagent 编排（4 个并行波次）

### 波次 0（Lead 亲自，10 min）
1. `git status` 确认；提交未跟踪文件；建 `docs/evidence/` 目录；
2. 跑一遍 `cargo fmt --check` + `cargo test --workspace`（确认 118/118 基线）；
3. 建 team task board（把 §3 全部任务写成 task，标依赖与写作用域）。

### 波次 1（3 个 subagent 并行，互不重叠）
| Agent | 任务 | Scope | 关键约束 |
|---|---|---|---|
| `watertight` | T9.1 + T9.3 的诊断部分 | `crates/aether-kernel/src/brep.rs`、`crates/aether-app/src/chassis.rs` | 先写诊断函数并跑出 3 条开边坐标；**严禁**用"删特征换水密"；修复后体积漂移 <0.5% |
| `frontend-stream` | T11.1a + T11.1b + T11.2 | `crates/aether-app/src/{server,commands}.rs`、`apps/workbench-ui/src/` | 先加后端 404 测试再改前端；jsdom 中二进制用 `Uint8Array` mock |
| `dsl` | T12.1 | `crates/aether-lang/src/` | 3 个失败测试先行；不改 app |

> 注意：`watertight` 与 `boot/CI` 不冲突；CI 任务 T9.2 由 Lead 自己做（5 分钟级），避免占 subagent。

### 波次 2（3 个 subagent 并行）
| Agent | 任务 | Scope |
|---|---|---|
| `catia-baseline` | T10.1 + T10.2 | `scripts/`、`crates/aether-app/tests/fixtures/`、`crates/aether-app/src/`（只读几何） |
| `kernel-sdf` | T13a | `crates/aether-kernel/src/sdf.rs` |
| `render-gpu` | T14.1 | `crates/aether-render/`、根 `Cargo.toml` |

> `catia-baseline` 要求：CATIA 同一时刻只有一个客户端；每件超时 90 s；失败件记录原因不中断。

### 波次 3（2–3 个 subagent，kernel 串行）
| Agent | 任务 | 说明 |
|---|---|---|
| `kernel-exact` | T13b → T13c | 串行，因同文件；每个子项完成即提交 |
| `spec-deep` | T12.2 | app 三类总装，独立 |
| `anchors` | T11.3 | app/mcp/ui 小范围，可与 spec-deep 并行（文件不重叠：server.rs vs 三总装） |

### 波次 4（Lead 亲自）
- T13d/T13e 时间盒研究（若波次 3 结束仍有余量，再派 1 个 `kernel-research`）；
- T14.2 最终验收、CATIA 复测、文档、阶段报告；
- 汇总每个 task 的 evidence，写入 `AETHER_CAD_PHASE9_14_REPORT.md`。

---

## 5. 门禁与提交协议（每个 subagent 必须遵守）

1. **一个 task 一个 commit**，conventional message：`feat(phase9): ...` / `fix(kernel): ...` / `test(...)` / `docs(...)`。
2. 提交前必须跑：
   - `cargo fmt --all -- --check`
   - `cargo clippy -p <crate> --all-targets -- -D warnings`（牵动 workspace 的跑全量）
   - `cargo test -p <crate>`（Lead 在合并后跑全量）
3. **证据落盘**：`docs/evidence/<task_id>.log` 保存关键命令输出（测试结果计数、CATIA 报告摘要、审计计数）。
4. **禁止**：放宽既有断言 / `#[ignore]` 掉失败测试 / 删除测试 / 硬编码 `"PASS"` / 在 `is_some()` 级别断言 / 对 CATIA 调 `Quit()` / 伪造 JSON。
5. **写作用域**：任何跨 scope 修改必须先报 Lead，由 Lead 改派或合并。
6. **并发编译**：多个 agent 同时 cargo 会串行等锁；若 `target/` 锁等待 >90 s，改用 `CARGO_TARGET_DIR=target/<agent>` 分目录（磁盘允许时）。

---

## 6. 停损与降级规则（防止"做不完就造假"）

| 情形 | 处理 |
|---|---|
| 研究项（T13c/d/e）超时盒 | **停止实现**，把"失败测试 + 诊断结论 + 已试方案"落盘，任务标 `partial`，不得改断言通过 |
| 水密根治 45 min 内无法定位 3 条开边 | 先加"开边诊断 + 断言"使问题可见（这本身是 M1 价值），再考虑降级为"仅修复 chassis 造型"并记录 |
| CATIA 单件导入超时/弹窗 | 记录该件 `status="TIMEOUT"`，继续；整轮失败件 >10 才停下排查 |
| wgpu 无可用适配器 | 必须走 WARP/`cpu_fallback` 并显式标记，不得渲染空白图充数 |
| 测试耗时目标达不到 | 提交 profiling 证据，拆长测到 release job，不删测试 |
| 任何任务导致全量测试变红 >30 min 无法修复 | `git revert` 该 task 的提交，标 `blocked`，继续其他任务 |

---

## 7. Definition of Done（分级交付，不再 all-or-nothing）

### M1（必达，可交付"阶段 9+11 完成"）
- [ ] T0.1/T0.2/T9.2 完成；工作树干净；CI 三 job 全绿（本地等价命令退出码 0）
- [ ] `18_Rear_Upright_LH` 开边被定位且有诊断函数；全 82 件构建日志 `Watertight warning` 计数 = 0（或剩余件有明确诊断+断言白名单）
- [ ] `/api/snapshot/abc/binary` → 404；前端 `Viewport3D` 使用二进制网格；生产包 grep `MOCK_` = 0
- [ ] 全量：`cargo test --workspace` 全绿；前端 45+ 全绿；fmt/clippy 干净

### M2（应达，可交付"阶段 10+12.1+13a/13b 完成"）
- [ ] CATIA 三脚本退出码 0（或失败件全部有原因）；`catia_volume_baselines.json` 覆盖 82/82
- [ ] DSL 跨实体 3 项测试通过；hash 级联失效测试通过
- [ ] SDF Surface Nets：`tri_boundary == 0`、法向非轴向、球形包络贴合
- [ ] Exact-First 管道化：网格与体积同源（`|V_mesh − V_exact|/V < 1e-6`）；降级零件带诊断码
- [ ] `chassis_boundary_eval ≤ 90 s` 或 profiling 证据

### M3（加分）
- [ ] 25 件 FACETED 分类表完成；至少 2 类原因可复现
- [ ] 13c/13d/13e 任一子项有可验证增量（滚球过渡面真实存在 / 圆柱壳抽壳壁厚误差 <0.05 mm / 多轴布尔 FACETED 减少）
- [ ] wgpu 渲染出非纯色 PNG（有 adapter 时 GPU，否则 WARP + 标记）

### M4（冲刺，仅在 M1–M3 全绿后）
- [ ] 全部 82 件 CATIA 复测 + 基准更新 + 三大总装重生成
- [ ] `FACETED_BREP ≤ 10/82`（未达成则记录真实数字与剩余分类）
- [ ] 最终报告 `AETHER_CAD_PHASE9_14_REPORT.md` 所有数字可由命令复现

---

## 8. 风险登记册

| 风险 | 概率 | 影响 | 缓解 |
|---|---|---|---|
| 水密根因是 BSP 焊接通病，牵动面大 | 中 | M1 延期 | 45 min spike 先诊断；只修通用焊接+该件造型，不重写 BSP |
| CATIA 弹窗/挂起阻塞 | 中 | Phase 10 中断 | per-part 超时；不 Quit；单客户端；失败件跳过 |
| wgpu 30 与 naga 0.19 并存编译冲突 | 中 | T14.1 延期 | 新开 `render-gpu` feature flag；不动现有 naga 用法 |
| DSL 改动破坏既有 golden 测试 | 中 | M2 回退 | 先加 `Solid` 变体不改旧路径；golden 测试为护栏 |
| 并发 cargo 锁竞争拖慢 | 高 | 时间浪费 | 分 `CARGO_TARGET_DIR` 或串行化 cargo 任务 |
| Subagent 造假压力 | 中 | 交付可信度 | §6 停损规则 + 证据落盘 + Lead 逐 task 抽检 |

---

## 9. 给新会话 Lead 的第一句话（可直接复制）

> 你接手 `G:\newcad` 的 AETHER-CAD 项目，基线 `master @ 12573c1`。先读 `AETHER_CAD_EXECUTION_PLAN.md`（本文件）§1 环境与 §3 任务表，然后按 §4 波次用 subagent 执行。**不要**重读全部历史报告，只读 §1.3 已核对的前提。每完成一个 task 立即提交并落盘证据；遇到研究项超时按 §6 停损，不得放宽任何断言。最终产出 `AETHER_CAD_PHASE9_14_REPORT.md` 并给出 M1–M4 达成情况。

---

## 10. 与原计划的差异摘要（供人工快速核对）

| 原计划 | 执行版 | 原因 |
|---|---|---|
| Phase 9–14 平铺"全部完成" | M1–M4 分级 DoD | 单个 session 无法保证研究项 |
| `python scripts/catia_*.py` | 指定 CATIA venv python + 超时 + 不 Quit | 本机默认 python 无 win32com |
| 先建基准再改内核 | 基准分两次采集，M2 基线不参与 M3 门禁 | 避免 Phase 13 让基线作废 |
| `FACETED ≤ 10` 作为总门禁 | 降为 M4 拉伸；M3 只要求不增加+分类 | 研究项不可保 |
| 测试 -40% | ≤90 s 单点或 profiling 证据 | 目标可证伪但不脆 |
| 未写 subagent 编排 | §3/§4 任务表+波次+scope | 用户明确要求 subagent 执行 |
| 未写停损 | §6 六条降级规则 | 防造假 |
| 未写环境事实 | §1 全部命令与路径已实测 | 新会话零试错 |
