# AETHER-CAD 下一阶段全量工作计划（Phase 9 – Phase 14）

> ⚠️ **执行版已取代本文件**：请以 [`AETHER_CAD_EXECUTION_PLAN.md`](./AETHER_CAD_EXECUTION_PLAN.md) 为准（分级 DoD、subagent 编排、环境事实、停损规则）。
> 本文件保留作为**技术背景与逐项技术方案**参考；其中 9 处需修正的执行细节见执行版 §2。技术前提已由 Lead 逐条核对源码（执行版 §1.3），全部属实。

> **制定日期**：2026-12-02  
> **基准输入**：
> - 另一 Agent 整改验收报告：[AETHER_CAD_REMEDIATION_REPORT.md](./AETHER_CAD_REMEDIATION_REPORT.md)（`deb97a0` / `628c12a` / `2573a19` / `f2c756f`）
> - 综合测试与独立验收报告：[AETHER_CAD_WORK_REPORT.md](./AETHER_CAD_WORK_REPORT.md)（`12573c1`，Lead 独立复跑 118 Rust + 45 前端 + 82 STEP 聚合审计）
> - 历史阶段计划：[AETHER_CAD_WORK_PLAN.md](./AETHER_CAD_WORK_PLAN.md)（Phase 0–8 已全部完成）
>
> **计划原则**：围绕两份报告共同确认的 **7 项诚实未竟边界**，按“先止血与实机闭环 → 再工程与语言贯通 → 后高阶几何内核攻坚 → 最终 GPU 渲染与全参数化”的优先级排序；**每一子项均给出具体改什么文件/函数、怎么做、以及可证伪的量化验收标准（退出码/断言/阈值）**。

---

## 0. 综合两份报告的起点盘点（已达成 vs 待攻克）

### 0.1 已达成基线（双方交叉复验一致）
| 维度 | 实测基线 | 证据 |
|---|---|---|
| Rust 测试与门禁 | `cargo test --workspace` **118 passed / 0 failed**；`cargo fmt --check` 通过；`clippy --all-targets -- -D warnings` **0 告警** | [AETHER_CAD_WORK_REPORT.md](./AETHER_CAD_WORK_REPORT.md#L150-L161) |
| 前端测试与构建 | `apps/workbench-ui` Vitest **45 passed / 0 failed**（255 断言）；`tsc --noEmit` 与 `vite build` 通过 | [AETHER_CAD_REMEDIATION_REPORT.md](./AETHER_CAD_REMEDIATION_REPORT.md#L19-L20) |
| 82 件 STEP 实体构成 | **57 `MANIFOLD_SOLID_BREP` + 25 `FACETED_BREP`**；`7,352 PCURVE` / `3,437 SURFACE_CURVE` / `239 SEAM_CURVE` | [AETHER_CAD_WORK_REPORT.md](./AETHER_CAD_WORK_REPORT.md#L157) |
| 三大总装实例与位姿 | Porsche **37** / Turbofan **104** / Chassis **73**；多体非固定链 14 步收敛（残差 `6.1e-4` ~ `9.8e-4 mm`）；位姿重放误差 `0` | [AETHER_CAD_REMEDIATION_REPORT.md](./AETHER_CAD_REMEDIATION_REPORT.md#L89-L94) |
| 核心参考件体积精度 | `05_OGV` **0.0163%**、`11_HPC` **0.0059%**、Class-A 座椅 **0.0017%**（对历史 CATIA 台账值） | [AETHER_CAD_WORK_REPORT.md](./AETHER_CAD_WORK_REPORT.md#L159) |

### 0.2 综合两份报告与源码核验确认的 7 项核心缺口
1. **缺陷与工程门禁缺口（P0）**：
   - `18_Rear_Upright_LH` 在 `chassis_boundary_eval` 与 CLI 构建期仍输出 `Watertight warning on '18_Rear_Upright_LH': tri_boundary=3`，并以 `FACETED_BREP` 出口（见 `crates/aether-app/src/chassis.rs:448` `build_rear_upright`）。
   - `chassis_boundary_eval` 在 debug 下耗时 **184–190 s**；`.github/workflows/ci.yml` 目前仅跑 Rust job，未纳入前端 `vitest` / `tsc` / `vite build` 及 Python 脚本语法检查。
2. **CATIA V5 实机闭环与全量体积回归缺口（P0）**：
   - `exports/*/catia_import_report.json` 仍为 11-30 / 12-01 旧数据；`scripts/catia_import_*.py` 与 `scripts/catia_audit_common.py` 门禁已就绪但未在 CATIA 实机重跑。
   - 自动化体积回归断言仅覆盖 **3/82 件**（`11_HPC`、`05_OGV`、Class-A 座椅），其余 79 件缺逐件基准守护。
3. **25/82 件 `FACETED_BREP` 与高阶几何内核缺口（P1–P2）**：
   - 经对本地 `exports/*/parts/*.stp` 逐件审计，**25 件 `FACETED_BREP`** 具体分布为：
     - Chassis（16 件）：`04_Front_Aluminum_Subframe`、`05_Front_Strut_Tower_Brace`、`06_Rear_MultiLink_Subframe`、`08_Front_Knuckle_LH`、`09_Front_Knuckle_RH`、`10_Front_Lower_Control_Arm`、`11_Front_Tension_Strut_Arm`、`15_Steering_Rack_Housing`、`18_Rear_Upright_LH`、`19_Rear_Upright_RH`、`20_Rear_Spring_Lower_Arm`、`21_Rear_Upper_Camber_Link`、`22_Rear_Toe_Control_Link`、`23_Rear_Trailing_Track_Link`、`24_Rear_Coilover_Damper_Body`、`33_M12_Suspension_Bolt`
     - Porsche 911（5 件）：`01_Chassis_Monocoque`、`15_Aero_Side_Mirror`、`18_Front_Alloy_Rim_20in`、`19_Rear_Alloy_Rim_21in`、`21_Brake_Caliper_6Piston`
     - Turbofan（4 件）：`02_Fan_Hub_Disk_Slotted`、`13_Combustor_Liner_Perforated`、`23_Accessory_Gearbox_Housing`、`26_M16_Hex_Bolt_Threaded`
   - 根本代码原因（已核实）：
     - `crates/aether-kernel/src/brep.rs:1284` `boolean_brep_fast` 仍**先走 `boolean_brep_bsp`**，且 `exact_boolean.rs:146` `boolean_exact_brep` 仅支持“纯平面”与“单圆柱减法（`is_cylinder_inside_box_faces`）”，其余布尔（多轴联合 Union/Subtract、曲面修剪、多面相交）均回退丢弃 `exact_brep`。
     - `crates/aether-kernel/src/healing.rs:172` 中 `let _ = RollingBallFilletSolver::solve_variable_radius_fillet(...)` 求解结果被丢弃，仍回退到 `build_edge_bevel_cutter`（平面棱柱切割）。
     - `crates/aether-kernel/src/healing.rs:346` `apply_shell_with_self_healing` 与 `apply_holed_shell`（基于 cardinal AABB 包络盒）尚未实现通用任意面偏置与自交消除。
     - `crates/aether-kernel/src/sdf.rs:45` `generate_lattice_infill_mesh` 实为体素六邻域阶梯方格片（`neighbor_outside`），而非 Marching Cubes / Surface Nets；`eval_brep_box_sdf` 仅查询包络盒而非真实 B-Rep 距离。
4. **前端二进制流、Mock 包体积剥离与 MCP 空间锚点缺口（P1）**：
   - `apps/workbench-ui/src/components/Viewport3D.tsx:110` 仍直接读取 JSON 快照内嵌 `activeStep.main_solid_mesh`，未调用 `backendClient.ts` 已测通的 `GET /api/snapshot/:i/binary`（`decodeMeshPacket`）。
   - `cadStore.ts:10-18` 静态导入 `aerospaceValveMockProvider.ts`，导致 mock 数据静态打入生产 JS 包。
   - `aether-mcp/src/tools.rs:598` `aether_get_spatial_anchors` 仍因缺少宿主机视口选点回传通道而固定返回 `supported: false`。
5. **`aether-lang` 跨实体引用缺口（P1）**：
   - `crates/aether-lang/src/evaluator.rs:119,163` 中 `EvalVal` 仅含 `Scalar / Vec3 / Text / Selector`，`Expr::Ident` 只能读取 `HashMap<String, f64>` 参数，不支持引用其他实体句柄做跨实体 CSG 运算。
6. **渲染管线缺口（P2）**：
   - `crates/aether-render/Cargo.toml` 无 `wgpu` 依赖，`pipeline.rs` 仅做 `naga` WGSL 校验，未将 `cad_pbr_edge.wgsl` / `ghost_boolean.wgsl` / `zebra_curvature.wgsl` 接入真实 GPU 离屏渲染管线。
7. **参数化深度与构建性能缺口（P2）**：
   - `ChassisSpec` / `PorscheSpec` / `TurbofanSpec` 仅线程化主尺度与关键特征（孔数/叶片数），大量子零件局部尺寸仍为硬编码常量。

---

## 1. 分阶段执行路线总览

| 阶段 | 优先级 | 主题 | 核心目标 | 主要作用域 |
|---|---|---|---|---|
| **Phase 9** | **P0** | 止血、水密根治与全栈 CI 门禁 | 消除 `18_Rear_Upright_LH` `tri_boundary=3`；全总装零边界断言；CI 覆盖 Rust+前端+Python | `aether-kernel` / `aether-app` / `.github/workflows` |
| **Phase 10** | **P0** | CATIA V5 实机复测与 82 件体积基准库 | 刷新 3 份 `catia_import_report.json`；全 82 件体积差实机过门禁；固化 82 件离线回归基准 | `scripts/` / `exports/` / `aether-app/tests/` |
| **Phase 11** | **P1** | 前端二进制流接管、Mock 剥离与锚点通道 | `Viewport3D` 切 `/api/snapshot/:i/binary`；生产包零 mock；打通 `/api/anchors` 让 `aether_get_spatial_anchors` 可用 | `apps/workbench-ui/` / `aether-app/server.rs` / `aether-mcp/` |
| **Phase 12** | **P1** | `aether-lang` 跨实体 DAG 与深度参数化 | `Expr::Ident` 支持 `Solid(u64)` 跨实体 CSG；三大 `Spec` 下沉至二级子零件关键尺寸 | `aether-lang/` / `aether-app/src/{chassis,porsche911,turbofan_engine}.rs` |
| **Phase 13** | **P1–P2** | 高阶几何内核攻坚（SSI / 圆角 / 抽壳 / SDF） | Exact-First 布尔减少 `FACETED_BREP`；真滚球 UV 裁剪缝合；通用偏置抽壳；Surface Nets / MC | `crates/aether-kernel/src/{brep,exact_boolean,healing,ssi_fillet,sdf}.rs` |
| **Phase 14** | **P2** | `aether-render` GPU 管线与最终总验收 | `wgpu` 离屏渲染接入 3 个 WGSL 着色器；三大总装重生成；全仓测试/门禁/报告封版 | `crates/aether-render/` / 全仓文档与验收 |

---

## 2. 逐阶段详细实施步骤与验收标准

### Phase 9：止血、水密根治与全栈 CI 门禁（P0）

#### P9.1 根治 `18_Rear_Upright_LH` 非流形边界告警（`tri_boundary=3`）
- **问题定位**：`crates/aether-app/src/chassis.rs:448-501` 的 `build_rear_upright(false, "18_Rear_Upright_LH")` 对主轴承环、脊柱、上下耳片、减振器安装座、卡钳支架及 7 组多向孔连续执行 11 次 `k_bool`，而 `19_Rear_Upright_RH` 未出现边界告警，唯一镜像差异位于 `shock_arm`（`y = if is_right { -66.0 } else { 10.0 }`）与 `shock_bore`（`y = 52.0 * ys`）。说明在 `y = 10.0` 处 `shock_arm` 与 `lca_foot` / `spine` 发生局部共面切碰或极窄 sliver 面片，导致 `boolean_brep_bsp` 后焊接产生 3 条未配对边界边（`tri_boundary=3`）。
- **具体做法**：
  1. 在 `crates/aether-kernel/src/brep.rs` 增加边界边定位诊断辅助函数 `diagnose_triangle_mesh_open_edges(solid: &BRepSolid) -> Vec<([f64; 3], [f64; 3])>`，打印 `18_Rear_Upright_LH` 的 3 条开放边精确坐标与所属特征 `provenance_feature`。
  2. 核查 BSP 布尔后的顶点焊接容差与共面偏移策略（`brep.rs` 中 `QuantizedVertex` 与微小 sliver 三角退化折叠逻辑），修复导致半边配对丢失的共面/近共面分裂缺陷（优先修内核通用鲁棒性；若属造型共面退化，同步消除 `chassis.rs:467-498` 的零厚度共面切碰）。
  3. 在 `crates/aether-app/src/chassis.rs`、`porsche911.rs`、`turbofan_engine.rs` 与 `crates/aether-app/tests/phase6_app_wiring_eval.rs` 中，对**所有 82 个零件**把“仅打印 `Watertight warning`”升级为显式断言：`assert!(solid.is_watertight && tri_boundary == 0)`（零告警零容忍）。
- **验收标准**：
  - [ ] 运行 `cargo run --release -p aether-app -- --build-chassis` 日志中不再出现任何 `Watertight warning`（`grep -c "Watertight warning"` 必须为 `0`）。
  - [ ] `18_Rear_Upright_LH` 的 `validate_triangle_mesh_manifold` 返回 `tri_boundary == 0`、`is_watertight == true` 且体积与修复前偏差 `< 0.5%`（确认非削减特征换来的伪水密）。
  - [ ] 新增内核级回归测试（构造与 `18_Rear_Upright_LH` 同构的共面/近共面连续布尔用例）纳入 `cargo test -p aether-kernel`，证明在旧逻辑下会复现 `tri_boundary > 0`、修复后稳定为 `0`。

#### P9.2 补齐全栈 CI 门禁与测试耗时优化
- **具体做法**：
  1. 剖析 `crates/aether-app/tests/chassis_boundary_eval.rs` 在 debug 下耗时 184.47 s 的热点（`--release` 仅 15.43 s，主要是重复全量重建底盘 + 细网格射线体素化/干涉扫掠）：拆分快速单元测试与长耗时集成基线，或对仅读网格缓存复用的构建步骤合并一次建库、多次断言，将 debug 下 `chassis_boundary_eval` 控制在 `<= 60 s`。
  2. 更新 `.github/workflows/ci.yml`：
     - 保留 `rust-check` job（`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --no-fail-fast`）；
     - 新增 `frontend-check` job（Node 20 + pnpm：`pnpm install --frozen-lockfile`、`pnpm exec tsc --noEmit`、`pnpm test -- --run`、`pnpm build`）；
     - 新增 `scripts-check` job（`python -m py_compile scripts/catia_audit_common.py scripts/catia_import_*.py` 及针对已知样例 `.stp` 的 `audit_step_file` 单测）。
- **验收标准**：
  - [ ] `cargo test --workspace --no-fail-fast` 在 debug 模式下总耗时比当前（~230 s）下降 **>= 40%**，且全部测试 `0 failed / 0 ignored`。
  - [ ] `.github/workflows/ci.yml` 本地等价命令（Rust 3 项 + 前端 3 项 + Python 语法与审计单测）全部退出码 `0`。

---

### Phase 10：CATIA V5 实机复测与 82 件体积基准库（P0）

#### P10.1 实机重跑三大总装 CATIA COM 导入与体积门禁
- **具体做法**：
  1. 在本机安装并可用 CATIA V5 的环境中，先用 release 模式全量重建三大总装：
     ```bash
     cargo run --release -p aether-app -- --build-porsche911
     cargo run --release -p aether-app -- --build-turbofan
     cargo run --release -p aether-app -- --build-chassis
     ```
  2. 依次运行三份已合入体积门禁的 CATIA COM 脚本：
     ```bash
     python scripts/catia_import_porsche911.py
     python scripts/catia_import_turbofan.py
     python scripts/catia_import_chassis.py
     ```
  3. 对任意 `volume_pass == false`（解析件 `> 0.5%` 或自由曲面/多面体 `> 1.0%`）或 `status != "OK"`（如 `SURFACE_ONLY` / `PARTIAL_HB`）的零件，逐一排查是 `exact_brep` 拓扑方向、参数域区间、还是三角网格离散密度问题并修复，直到三脚本全部以退出码 `0` 通过。
- **验收标准**：
  - [ ] `python scripts/catia_import_{porsche911,turbofan,chassis}.py` 三个脚本均返回 **退出码 `0`**。
  - [ ] 刷新后的三份 `exports/*/catia_import_report.json` 中：
    - 82 件唯一零件 CATIA 导入 `status` 为 `OK` 比例达到 **100%（82/82）**；
    - 所有解析 `MANIFOLD_SOLID_BREP`（非 B-Spline）零件 `volume_delta_pct <= 0.5%`；
    - 所有自由曲面与 `FACETED_BREP` 零件 `volume_delta_pct <= 1.0%`；
    - `11_HPC`、`05_OGV`、Class-A 座椅及新修复的 `18_Rear_Upright_LH` 实测误差均有最新 JSON 与总装 CATIA 截图留档。

#### P10.2 建立 82 件全量离线体积与表示类型回归基准
- **具体做法**：
  1. 将实机验证通过的 82 件体积台账（含 `part_number`、`step_repr_kind`、`catia_volume_mm3`、`max_tol_pct`）固化为仓库版本化基准文件 `crates/aether-app/tests/fixtures/catia_volume_baselines.json`。
  2. 新增集成测试 `crates/aether-app/tests/volume_baseline_gate.rs`（或并入 `industrial_stp_export_verification.rs`）：遍历三大总装构建出的全部 82 件实体，逐件比对内核体积与基准台账（而不再仅守卫 3 个参考件），同时校验每件的 `step_repr_kind` 不得从 `MANIFOLD_SOLID_BREP` 发生回退。
  3. 同步梳理 25 件 `FACETED_BREP` 清单，按“可由 Phase 13 Exact Boolean 升级为 `MANIFOLD_SOLID_BREP`”与“纯离散网格（如渐开线齿/螺纹/晶格）”建立分类表，作为 Phase 13 的逐件验收靶标。
- **验收标准**：
  - [ ] `catia_volume_baselines.json` 覆盖全部 **82/82** 零件，无缺项、无占位值。
  - [ ] `cargo test -p aether-app --test industrial_stp_export_verification` 显式断言 82 件体积偏差全部落在基线容差内，且任一零件体积漂移 `> 1%` 或从 `MANIFOLD_SOLID_BREP` 退化为 `FACETED_BREP` 时测试必失败。

---

### Phase 11：前端二进制流接管、Mock 剥离与锚点通道（P1）

#### P11.1 `Viewport3D` 切换至零拷贝二进制网格流 `/api/snapshot/:i/binary`
- **具体做法**：
  1. 后端 `crates/aether-app/src/server.rs`：
     - `POST /api/evaluate` 支持可选参数 `{ "source_code": "...", "include_mesh": false }`（默认可保持向后兼容，前端实时同步传 `include_mesh: false`），在 `include_mesh == false` 时返回的 `snapshots` 仅保留轻量元数据（`step_index`、`feature_name`、`op_kind`、`volume_mm3`、`diagnostics` 等），跳过大网格 JSON 数组序列化。
     - 确保 `GET /api/snapshot/:i/binary` 对非法索引（非数字或越界）准确返回 `404`（当前 `unwrap_or(0)` 会把非数字字符串静默当成第 0 步，需修复为严格 `parse::<usize>()` 校验）。
  2. 前端 `apps/workbench-ui/src/api/backendClient.ts` & `store/cadStore.ts` & `components/Viewport3D.tsx`：
     - `cadStore.ts` 新增 `activeDecodedMesh: DecodedMeshPacket | null` 及 `loadBinaryMeshForStep(stepIndex)`，在 `syncWithBackend` 与 `setActiveStepIndex` 处于 `live` 模式时调用 `client.fetchSnapshotBinary(stepIndex)`。
     - `Viewport3D.tsx` 优先直接使用 `activeDecodedMesh` 中的 `Float32Array`（`positions` / `normals` / `distToIntersection` / `edgePolylines`）与 `Uint32Array`（`indices` / `triangleFaceIds`）构建 `THREE.BufferAttribute`，仅在 `mockMode === true` 时回退到 `activeStep.main_solid_mesh`。
     - 同步接入 `activeDecodedMesh.ghost` 渲染 Ghost Booleans（不再仅依赖 JSON 快照）。
- **验收标准**：
  - [ ] 后端单测验证：`GET /api/snapshot/abc/binary` 返回 `400/404`（不再静默回落索引 0）；`POST /api/evaluate` 在 `include_mesh: false` 时载荷不包含 `positions` 浮点长数组，且随后 `GET /api/snapshot/:i/binary` 可准确解码（魔数 `0x41455448`、64 字节头、`trailingBytes === 0`）。
  - [ ] 前端 Vitest 新增测试：mock `fetch` 拦截 `/api/evaluate`（返回空网格快照 + `include_mesh: false`）与 `/api/snapshot/0/binary`（返回二进制包），断言 `cadStore` 与 `Viewport3D` 成功使用二进制 `Float32Array`/`Uint32Array` 渲染而非报错。

#### P11.2 生产包彻底剥离 `aerospaceValveMockProvider`
- **具体做法**：
  1. 修改 `apps/workbench-ui/src/store/cadStore.ts` 与 `src/config/runtime.ts`：移除顶层静态 `import { ... } from "../providers/aerospaceValveMockProvider"`，改为仅在 `import.meta.env.VITE_USE_MOCK === "1"` 分支内使用动态 `await import("../providers/aerospaceValveMockProvider")`，或通过 Vite `resolve.alias` 在非 mock 构建时替换为极简空桩模块。
  2. 确保 `cadStore` 初始化时不再同步调用 `createMockWorkbenchData()`，mock 模式下由异步初始化动作加载并保持 `MockDataBadge` 显示。
- **验收标准**：
  - [ ] 默认执行 `pnpm --dir apps/workbench-ui build`（未设 `VITE_USE_MOCK=1`）后，扫描 `apps/workbench-ui/dist/assets/*.js`：`MOCK_AetherServoValve`、`DEFAULT_SERVO_VALVE_AETHER` 字符串出现次数 **必须为 `0`**。
  - [ ] 设置 `VITE_USE_MOCK=1` 执行 `pnpm --dir apps/workbench-ui build` 与 `pnpm test -- --run`，mock 模式仍完整可用且显示 `MOCK DATA` 徽标；全部 `>= 48` 项 Vitest 测试通过。

#### P11.3 打通宿主机视口选点 → `aether_get_spatial_anchors` 真实链路
- **具体做法**：
  1. `crates/aether-mcp/src/server.rs` 与 `tools.rs`：为 `AetherMcpServerState` 增加 `spatial_anchors: Vec<SpatialAnchorContract>` 字段及写入接口；当 `spatial_anchors` 非空时，`aether_get_spatial_anchors` 返回 `tool_ok("aether_get_spatial_anchors", "host_viewport", ...)`（`supported: true`）；当未注入时保持 `tool_unsupported(...)`（诚实原则不破坏）。
  2. `crates/aether-app/src/server.rs`：新增 `POST /api/anchors`（接收并校验 `SpatialAnchorContract` 数组，更新 `srv.state.spatial_anchors`）与 `GET /api/anchors`。
  3. `apps/workbench-ui`：`cadStore.ts` 中 `addSpatialAnchor` 在 `live` 模式下将锚点同步 `POST /api/anchors` 到后端（失败记录 `lastError`），并在 `backendClient.ts` 补齐对应客户端方法与单测。
- **验收标准**：
  - [ ] `crates/aether-mcp` 单测：空状态调用 `aether_get_spatial_anchors` 仍返回 `supported: false, status: "unsupported"`；经 `POST /api/anchors` 注入 1 个选面锚点后，再调用 `aether_get_spatial_anchors` 返回 `supported: true, source: "host_viewport"` 且坐标/法向/面 ID 与注入一致。
  - [ ] `aether-app` HTTP 分发单测覆盖 `POST /api/anchors`（含非法 JSON 返回 `400`）与 `GET /api/anchors`。

---

### Phase 12：`aether-lang` 跨实体 DAG 引用与深度参数化（P1）

#### P12.1 `aether-lang` 支持跨实体变量绑定与 CSG 图引用
- **具体做法**：
  1. 检查并扩充 `crates/aether-lang/src/ast.rs` 与 `parser.rs`：确认支持多 `let solid_a = ...` / `let solid_b = ...` 管道声明，以及把实体标识符作为参数传入 `boolean_union(base = a, tool = b)`、`boolean_subtract(base = a, tool = b)`、`boolean_intersect(base = a, tool = b)`。
  2. 修改 `crates/aether-lang/src/evaluator.rs`：
     - 将 `EvalVal`（第 119 行）扩展增加 `Solid(u64)` 变体；
     - 在 `IncrementalDagEvaluator::evaluate` 中维护 `solid_env: HashMap<String, (u64, u64)>`（记录实体名对应的 `(solid_handle, pipeline_end_hash)`）；
     - 修改 `eval_expr` 中 `Expr::Ident(name, _)`（第 163 行）：先查标量 `env`，未命中时查 `solid_env` 返回 `EvalVal::Solid(handle)`；同时将上游输入实体的 `pipeline_end_hash` 混入当前 `compute_step_hash`，保证上游 `solid_b` 参数改动时，下游引用 `solid_b` 的 `boolean_subtract` 缓存必定失效重算；
     - 在 `execute_call_on_kernel` 中打通 `boolean_union` / `boolean_subtract` / `boolean_intersect` 对 `EvalVal::Solid(tool_handle)` 的调度（调用 `GeometryKernelTrait::boolean_op`）。
- **验收标准**：
  - [ ] `crates/aether-lang` 新增至少 3 项集成测试：
    1. `.aether` 脚本同时定义 `housing` 与 `bore` 两个独立管线并在第三步执行 `boolean_subtract(base = housing, tool = bore)`，断言最终体积等于 `V(housing) - V(bore ∩ housing)`（容差 `< 0.1%`）；
    2. 修改 `bore` 的半径参数后重新增量求值，断言 `housing` 前序缓存命中（`cache_hits > 0`），而 `bore` 与下游 `boolean_subtract` 必重新求值（`kernel_calls >= 2`）且体积随之变化；
    3. 引用未定义实体名时报错，不静默忽略。

#### P12.2 三大总装 `Spec` 二级参数全量化
- **具体做法**：
  1. 审计 `crates/aether-app/src/{chassis,porsche911,turbofan_engine}.rs` 中的关键局部常量：
     - `ChassisSpec`：补充前后转向节主轴承孔径、控制臂壁厚/截面高、制动盘外径与厚度、弹簧线径与圈数等；
     - `PorscheSpec`：补充轮毂轮辋直径/宽度（关联轮胎外径匹配）、制动卡钳活塞包络、车身翼子板/侧裙厚度；
     - `TurbofanSpec`：补充 N1/N2 主轴外径、压气机盘轮毂孔径、涡轮盘厚度与叶尖设计间隙余量。
  2. 为所有新增 `Spec` 字段建立边界校验函数 `validate(&self) -> Result<(), String>`（防零/负/干涉非法输入），替换对应构建函数内的魔法数字。
- **验收标准**：
  - [ ] `phase6_app_wiring_eval`（或新增 `phase12_spec_eval`）针对三大总装各改至少 **3 组二级参数**（例如制动盘外径、压气机轮毂孔径、轮辋直径），断言重建后对应零件体积、外包络及关联配合位姿均按物理规律单调变化。
  - [ ] 非法 `Spec` 参数（如负壁厚、轮毂内径大于外径）被 `Spec::validate` 拦截并返回 `Err`。

---

### Phase 13：高阶几何内核攻坚（Exact-First Boolean / 真滚球圆角 / 通用抽壳 / Surface Nets）（P1–P2）

> 本阶段直击 [AETHER_CAD_WORK_REPORT.md §7](./AETHER_CAD_WORK_REPORT.md#L188-L189) 与 [AETHER_CAD_REMEDIATION_REPORT.md §5](./AETHER_CAD_REMEDIATION_REPORT.md#L116-L119) 中明确列出的内核算法边界。按可控增量拆分 4 个子项。

#### P13.1 Exact-First 布尔与多面解析/SSI 裁剪（压降 25 件 `FACETED_BREP`）
- **现状痛点**：`brep.rs:1284` `boolean_brep_fast` 先跑 `boolean_brep_bsp`，而 `exact_boolean.rs:146` `boolean_exact_brep` 只支持纯平面与单圆柱减法，导致 25/82 件多特征零件在第二次布尔或非 Z 向孔/Union 后即丢弃 `exact_brep` 回退 `FACETED_BREP`。
- **具体做法**：
  1. **架构反转（Exact-First）**：在 `boolean_brep_fast` 中，当 `base.exact_brep` 与 `tool.exact_brep` 同时存在时，**优先调用 `boolean_exact_brep`**；若成功且通过 `validate_closed_manifold` 与 `validate_strict_three_curve_consistency`，则直接通过 `tessellate_exact_brep_to_solid(&exact_res)` 生成同步的网格与解析体积（彻底消除"exact 与网格不同源"问题）；仅当 `boolean_exact_brep` 显式返回无法处理的拓扑退化时，才降级走 `boolean_brep_bsp` 并置 `exact_brep = None`（诚实导出 `FACETED_BREP`）。
  2. **扩充 `exact_boolean.rs` 解析/SSI 布尔覆盖面**：
     - 完整支持任意轴向多圆柱孔减法与**圆柱/凸台与平面基体的 `BooleanUnion`**（目前 16 个底盘件和 `02_Fan_Hub`、`23_Gearbox` 大量死于 `Box + Cylinder Union` 或斜交圆柱 Union）；
     - 完善 `intersect_exact_surfaces` 返回的 `SurfaceIntersectionCurve`（`LineSegment` / `Circle` / `Ellipse` / `BSpline`）到 `TopoEdge` + 双面 `ParametricCurve2D` 的修剪分割与内外环分类（`classify_face_fragments` 基于内外法向射线/点积判定保留/裁剪/翻转）；
     - 对相交面界域内的种子网格搜索改用全 UV 包围盒采样（当前 `exact_boolean.rs:90-93` 硬编码 `u = iu * 1.2, v = iv * 10.0`，容易漏掉局部曲面交线），并接入多分支跟踪（避免只追踪一条分支）。
- **验收标准**：
  - [ ] `cargo test -p aether-kernel --test brep_ssi_suite` 新增覆盖：`Box ∪ Cylinder`、`Cylinder ∪ Cylinder（正交与斜交）`、`Plane–Cone` / `Plane–Torus` / `NURBS–Plane` Exact Boolean 用例，全部满足 `validate_closed_manifold == Ok(())` 与 `validate_strict_three_curve_consistency <= 1e-3 mm`。
  - [ ] 82 件独立 STEP 中 `FACETED_BREP` 数量由当前的 **25 件** 显著下降至 **<= 10 件**（重点将 `04_Subframe`、`06_Subframe`、`08/09_Knuckle`、`18/19_Upright`、`24_Damper`、`02_Fan_Hub`、`23_Gearbox` 等解析构造为主的多轴体升级为 `MANIFOLD_SOLID_BREP` + `PCURVE`），且升级件均通过 CATIA 实机/体积门禁。

#### P13.2 真滚球变半径圆角与 B-Rep UV 边界裁剪缝合
- **具体做法**：
  1. 在 `crates/aether-kernel/src/healing.rs:165-190` 停止丢弃 `RollingBallFilletSolver::solve_variable_radius_fillet` 的返回结果（删除 `let _ =` 与平面棱柱 BSP 回退主路径）。
  2. 在 `ssi_fillet.rs` 补全 `RollingBallFilletSolver` 的完整输出结构 `RollingBallFilletPatch`：包含接触轨道 1（`contact_rail_1_3d`, `rail_1_uv_on_s1`）、接触轨道 2（`contact_rail_2_3d`, `rail_2_uv_on_s2`）、以及双三次有理/近似 B-Spline 滚球过渡面（精确圆弧截面插值，支持等半径与变半径 `r0 -> r1`）。
  3. 在 `healing.rs` 实现 `splice_rolling_ball_fillet_into_exact_brep`：
     - 将原始相邻面 `f1`、`f2` 按 `rail_1_uv` / `rail_2_uv` 裁剪掉旧角边区域；
     - 插入过渡圆角面及其端帽/顶点 blend（三边交汇角隅三角/五边补片）；
     - 全量校验三曲线一致性与拓扑闭合后生成网格；若遇到当前尚不支持的非解析/退化边，记录明确降级诊断（`SelfHealingWarningContract`）再走几何切割 fallback。
- **验收标准**：
  - [ ] 新增测试验证：对长方体/圆柱凸台棱边施加等半径（如 `R=5 mm`）与变半径（如 `R=3 mm -> 8 mm`）圆角后，产物保留 `ExactManifoldSolidBRep`，面清单中真实包含 `Cylindrical` 或 `BSpline` 过渡面（不再是纯平面折线棱柱），`tri_boundary == 0`，三曲线一致性误差 `<= 1e-3 mm`，体积解析误差 `< 0.1%`。
  - [ ] 原有的 12 步自愈回退测试继续通过，且超限半径触发的 `SelfHealingWarningContract` 与降级后几何完全一致。

#### P13.3 通用 B-Rep 偏置抽壳（摆脱 AABB 盒限制）
- **具体做法**：
  1. 替换 `crates/aether-kernel/src/healing.rs:346` 的 `apply_shell_with_self_healing` 与 `:454` `apply_holed_shell` 中的 cardinal AABB 包络盒近似：
     - 解析/Exact 路径：对保留封闭面逐面沿内法向偏置 `thickness_mm`（`Plane` 沿法向平移、`Cylindrical` 半径缩/扩 `±t`、`Spherical` 半径 `±t`、`BSpline` 按采样网格法向偏置拟合），对相邻偏置面求交重建内壳边与顶点，将开口面（`open_faces`）连接内外边界形成环形侧壁。
     - 网格/自交修复路径：对曲率半径 `< thickness_mm` 引起的自交折叠面进行局部面片裁剪与拓扑清理（而不是直接报 `flipped_area > 5%` 失败），保留斜切台/锥台/含非轴向孔壳体的真实等壁厚。
- **验收标准**：
  - [ ] 新增抽壳测试矩阵覆盖：斜切棱台抽壳、含非 Z 轴倾斜通孔的壳体、圆柱/半球壳体，断言抽壳后满足 `is_watertight == true`、`tri_boundary == 0`，且抽样截面测量壁厚与目标 `thickness_mm` 误差 `< 0.05 mm`；解析长方体/圆柱抽壳体积与解析闭式公式误差 `< 0.05%`。

#### P13.4 SDF Surface Nets / Marching Cubes 与真实 B-Rep 距离场
- **具体做法**：
  1. 在 `crates/aether-kernel/src/sdf.rs` 中将 `eval_brep_box_sdf` 升级为 `eval_brep_mesh_sdf(solid: &BRepSolid, pt: Vector3<f64>)`（借助 BVH/空间网格加速三角形最近点距离 + 射线奇偶内外符号判定，使任意非方盒轮廓如翼型/铸件都能准确裁剪晶格包络）。
  2. 重写 `generate_lattice_infill_mesh`：实现标准 **Surface Nets**（或 **256-case Marching Cubes**）：在符号跳变棱上通过线性插值/二次插值求零等值面点、生成平滑共边三角网、并按中心差分梯度 `∇SDF / ||∇SDF||` 赋顶点法向；确保相邻体素共享顶点索引（不再每面片重复 push 4 个独立顶点造成非水密裂隙）。
- **验收标准**：
  - [ ] 对球体/圆环包络 + `Gyroid` / `SchwarzP` 晶格执行 `generate_lattice_infill_mesh`：
    - 输出网格经过 `validate_triangle_mesh_manifold` 校验，`tri_boundary == 0`（封闭边流形）；
    - 法向不再局限于 `±X/±Y/±Z` 轴向（斜角三角面法向与理论梯度夹角中位数 `< 10°`）；
    - 在球形包络下生成的点阵严格贴合球面包络（不再呈立方体阶梯外框）。

---

### Phase 14：`aether-render` GPU 管线与最终总验收（P2）

#### P14.1 接入 `wgpu` 真实离屏 GPU 光栅管线
- **具体做法**：
  1. 在 `crates/aether-render/Cargo.toml` 引入 `wgpu`（与当前 `naga` 版本对齐，支持 Vulkan/DX12/Metal 及 headless 软件适配器），实现 `GpuOffscreenRenderer`。
  2. 将现有 `crates/aether-render/src/shaders/{cad_pbr_edge,ghost_boolean,zebra_curvature}.wgsl` 绑定至真实 `wgpu::RenderPipeline`（顶点缓冲区上传 `positions` / `normals` / `dist_to_intersection`、深度缓冲、Uniform 相机矩阵与 Section Cut 平面），离屏渲染至 `Rgba8UnormSrgb` 纹理并回读为 PNG。
  3. 保留 `headless_vlm.rs` CPU 光栅器作为无 GPU/headless 驱动环境下的显式降级路径，在渲染元数据中明确记录 `renderer_backend: "wgpu_gpu" | "cpu_fallback"`（禁止静默伪装）。
- **验收标准**：
  - [ ] 在有 GPU/软件光栅适配器的环境下，`aether-render` 新增测试分别用 `cad_pbr_edge.wgsl`、`ghost_boolean.wgsl`、`zebra_curvature.wgsl` 渲染标准参考体并生成非纯色 PNG（像素方差与斑马纹周期条纹可检出）。
  - [ ] 无可用适配器时准确切至 `cpu_fallback` 并显式标出 `renderer_backend = "cpu_fallback"`，不 panic、不返回空白图。

#### P14.2 全仓总验收与文档封版
- **具体做法**：
  1. 重新生成三大总装产物并重跑 CATIA COM 实机导入脚本。
  2. 全量执行全部静态检查、单元测试、集成测试、前端测试与构建、82 件 STEP 审计脚本。
  3. 更新 `README.md`、`CHANGELOG.md`、刷新 `AETHER_CAD_WORK_REPORT.md`（或新增阶段验收报告），确保文档中所有数字均可由命令行直接复现。
- **总验收标准（全部满足方可视为完成）**：
  - [ ] `cargo fmt --all -- --check` 退出码 `0`。
  - [ ] `cargo clippy --workspace --all-targets -- -D warnings` `0` 告警。
  - [ ] `cargo test --workspace --no-fail-fast` **100% 通过**（含 Phase 9–14 新增全部断言，82 件体积回归测试全绿）。
  - [ ] `pnpm --dir apps/workbench-ui test -- --run`、`tsc --noEmit`、`vite build` 全绿，且默认生产包零 mock 泄露。
  - [ ] 三大总装水密性 `100%`（**0 条 `Watertight warning`**），`FACETED_BREP <= 10 / 82`，CATIA 实机导入脚本 **3/3 退出码 `0`**。

---

## 3. 执行守则（延续并升级）

1. **禁止写作用域越界**：并行开发时按 `aether-kernel` / `aether-lang` / `aether-app` / `aether-mcp` / `apps/workbench-ui` / `aether-render` 隔离文件锁，由统一集成合入并跑全量门禁。
2. **Every Claim Has a Failing-First Test**：每个阶段新增的能力（水密修补、二进流渲染、跨实体 DSL、Exact Boolean、真滚球、抽壳、Surface Nets、GPU 渲染）都必须先写出能在旧代码上稳定失败的测试，再合入实现。
3. **诚实不掩盖**：CATIA 实机未跑的机器上不造假 JSON；GPU 不可用时显式标注 `cpu_fallback`；仍无法解析布尔的个别复杂自由曲面继续诚实导出 `FACETED_BREP`。
