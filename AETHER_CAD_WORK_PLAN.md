# AETHER-CAD 工作计划（重建版 · 执行中）

> 生成时间：2026-12-02 00:50（Asia/Shanghai）
> 本文件由 lead agent 依据**仓库可验证状态**重建，用作团队执行与验收基准。

## 0. 交接说明（重要）

上一顺位 Agent 的"交接文档"**当时未在工作区/仓库/会话存储中找到**（已核查：仓库全文件树、`git log`/`git stash`/`git notes`、`~/.dsh` 会话与 token 记录、Codex/Claude 会话库、`%TEMP%`）。**后续补记（2026-12-02 11:00）**：该文档实际为 `C:\Users\zsfzr\.gemini\antigravity\brain\c42991fb-5b8d-4f6f-a9d6-ef051bd1ef85\optimization_plan.md`（257 行，Antigravity 会话目录内，不在仓库中）。可恢复的交接事实（当时可用的）是三处硬证据：

1. **Git 提交** `f0148eb`（2026-12-01 22:53）：`chore(phase0-phase1): establish git baseline, fix clippy/paths, harden watertightness and CHS-SIL-02 bores`
2. **`CHANGELOG.md`**：Phase 0 / Phase 1 已完成事项清单
3. **未提交工作树**：8 个 `aether-kernel` 文件，`+1868 / −228` 行 = 明确进行中的 **Phase 2**

据此 + `AETHER_CAD_DEEP_ANALYSIS.md` §8 路线图，重建如下计划。计划中每一项都给出**可证伪的验收条件**。

## 1. 当前基线（lead agent 实测，2026-12-02 00:47）

| 项 | 状态 |
|---|---|
| `cargo test --workspace --no-fail-fast` | **仅 1 个失败**：`aether-kernel::brep::tests::test_exact_kernel_and_step_volume_consistency`（Class-A 座椅加厚体 PCurve err=1.2619 > tol=0.01） |
| 其余全部测试 | 通过（kernel 12、app 5+2、golden 11、assembly 7、math/render/lang/mcp 等） |
| `cargo clippy --workspace --all-targets` | Phase 1 声称 0 warning（需复核，`-D warnings` 为准） |
| 未提交改动 | 编译通过，Phase 2 进行中 |
| 交付物 | `exports/` 82 STEP + 3 CATProduct；未重新生成（Phase 2 会改变精确体积） |

## 2. 阶段计划

### Phase 2 — 内核精确性硬化【进行中 · 阻塞全流程】
文件：`crates/aether-kernel/**`（仅此 scope）

- P2.1 `ExactSurface3D::project_point_to_uv`：解析面闭式反解 + NURBS 阻尼 Gauss-Newton 反解
- P2.2 `synthesize_pcurve_for_edge` / `interpolate_cubic_bspline_2d` / `populate_missing_pcurves`：为每个 CoEdge 生成 `pcurve_uv`
- P2.3 `validate_three_curve_consistency` / `validate_strict_three_curve_consistency`：`||C3D(t) − S(u(t),v(t))|| ≤ tol`
- P2.4 精确体积：Pappus + Gauss-Legendre/Dunavant 求积替代 40 段弦逼近，消除 0.411% 系统偏差
- P2.5 三角网格焊接/BSP 稳健性：`QuantizedVertex` 容差焊接、T-junction、有向边计数、ear-clip 3D 多边形

**验收（缺一不可）**
- [ ] `cargo test -p aether-kernel` 全绿（含 `test_exact_kernel_and_step_volume_consistency`、`test_knuckle_carrier_union_and_shutline_split_are_watertight`）
- [ ] `cargo test --workspace` 全绿
- [ ] `cargo clippy -p aether-kernel --all-targets -- -D warnings` 通过
- [ ] 精确体积测试对上 CATIA 参考值：`11_HPC` 2,817,238.60 mm³、`05_OGV` 17,830,601.77 mm³、座椅 11,250,018.18 mm³，容差 0.1%
- [ ] 不破坏既有 public API（下游 `aether-app` 不改即可编译）

### Phase 3 — MCP 工具去伪（P1.6）
文件：`crates/aether-mcp/**`（+ `aether-contracts` 如需 schema）

- 7 个桩（`render_section_cut`、`fit_nurbs_from_point_cloud`、`evaluate_surface_continuity`、FEA、`search_standard_parts`、`get_spatial_anchors`、`evaluate_dfm` 类）→ **要么真实现，要么返回 `{"supported": false, "reason": ...}`**，禁止返回看似成功的假数据
- `default_fallback_snapshot` 的 8 处生产调用：删除或用 `source: "mock"` + `degraded: true` 显式标记
- `test_mcp_24_tools_schema_and_dispatch` 从"`is_some()` 即过"升级为**校验返回结构与语义**

**验收**：`cargo test -p aether-mcp` 全绿；新增单测证明桩工具返回 `supported:false`；mock 路径必带 `source` 字段；clippy `-D warnings` 通过。

### Phase 4 — 装配求解与干涉（P1.9 / P1.10）
文件：`crates/aether-assembly/**`

- 配合求解器：支持 ≥6 类配合（重合/同轴/平行/距离/角度/相切）、多活动件、DOF 分析、过约束检测与诊断、真实收敛判据（残差 + 迭代上限，`max_iters=0` 不得返回 `converged=true`）
- 干涉：补**包含判定**与共面重叠；检测几何 == 导出几何
- 修结构性恒 0：`jounce` 尊重 `world_origin`；`n1_kinematic_sweep` 必须产生真实半径变化

**验收**：新增测试覆盖"单活动件伪收敛"回归、包含干涉用例、world_origin 用例；`cargo test -p aether-assembly` 全绿。

### Phase 5 — FEA/DFM 接真实几何（P1.11）
文件：`crates/aether-assembly/src/fea_lite.rs`、`dfm.rs`

- FEA 从真实 B-Rep 体素化（不再硬编码 100×20×10）
- DFM 孔深用真实轴向（非 bbox-Z）、壁厚/拔模用真实面判定

**验收**：对同一零件改尺寸后 FEA 网格/结果随之变化（测试断言）；DFM 检出已知缺陷件。

### Phase 6 — 参数化层（P2.12）
文件：`crates/aether-app/**`

- 三大总装引入 `spec` 结构体 + 设计表（改参数 → 重建 → 断言关键尺寸）
- STEP 导出使用**求解后位姿**（当前用原始 `placements`）
- 总装构建器接入 `ERR_NO_OP_BOOLEAN` 后的特征数断言

**验收**：参数回归测试（改 2 个参数，断言孔数/壁厚/总长/体积变化符合预期）；导出 STEP 位姿 == 求解位姿。

### Phase 7 — 前端（P2.13）
文件：`apps/workbench-ui/**`

- 补 `postcss.config.js`；建真实 vitest 套件（≥10 个有意义断言）；接通后端 IPC；删除/隔离 mock exporter

**验收**：`npm i && npm test` 全绿；测试覆盖 store 状态机与参数面板。

### Phase 8 — 文档与最终验收
- 更新 `CHANGELOG.md`、`README.md`、`AETHER_CAD_DEEP_ANALYSIS.md` 中与现状不符的表述
- 重新生成 `exports/`（如 Phase 2 改变体积）
- 产出最终验收报告（每项计划 → 证据行号/命令/结果）

## 3. 执行进度（lead agent 实时更新）

| 阶段 | 状态 | 提交 | 验收证据 |
|---|---|---|---|
| Phase 0 工程卫生 | ✅ 完成 | `f0148eb` | 无硬编码路径、CI/工具链/许可证齐备 |
| Phase 1 验证硬化 | ✅ 完成 | `f0148eb` | 真 `assert!`、watertight 计算化、`ERR_NO_OP_BOOLEAN` 接线 |
| Phase 2 内核精确性 | ✅ 完成 | `cba0b41` | 三曲线一致性 <1e-12（侧壁）、体积对 CATIA 0.002–0.016%、kernel 17 测试全绿 |
| Phase 3 MCP 去伪 | ✅ 完成 | `0e2a630` | 24 工具全部带 `source/supported`，7 桩→4 真实现 + 1 显式 unsupported + 2 需真快照；27 测试 |
| Phase 4 装配/干涉/FEA/DFM | ✅ 完成 | `5272b6b` | 迭代 0 不再伪收敛、containment 检测、world_origin 运动学、体素 FEA；28 测试 |
| Phase 7 前端 | ✅ 完成 | `9f3b996` | 45 测试 / 255 断言、Tailwind 编译、mock 需 `VITE_USE_MOCK=1` |
| Phase 6 应用层接线 + 参数化 | ✅ 完成 | `2573a19` | `Spec` 线程化参数、多体非固定配合链求解后导出、`PoseExportAudit`、实障碍跳动与 72 步叶片扫掠 |
| Phase 5 FEA/DFM（并入 Phase 4） | ✅ 完成 | `5272b6b` | 真实几何体素化、真实孔轴深 |
| Phase 8 文档/格式化/最终验收 | ✅ 完成 | `f2c756f` | `cargo fmt`、`clippy`、`cargo test --workspace` (118/118)、`vitest` (45/45)、STEP AP242/HLR/CATIA 门禁与 [AETHER_CAD_REMEDIATION_REPORT.md](./AETHER_CAD_REMEDIATION_REPORT.md) |

> 全过程工作报告（含审计→计划→整改→交叉检测→最终验收的完整链路与实测数据）：[AETHER_CAD_WORK_REPORT.md](./AETHER_CAD_WORK_REPORT.md)。

## 4. 执行规则

1. 写作用域互斥：kernel / mcp / assembly / app / ui 各由唯一 Agent 拥有，禁止跨 scope 写。
2. 每阶段完成必须：`cargo test --workspace` 全绿 + `cargo clippy --workspace --all-targets -- -D warnings` 通过 + 独立提交。
3. 禁止硬编码 `"PASS"`、禁止 `is_some()` 式断言、禁止静默 mock 回落。
4. 所有"能力声明"必须绑定一个会失败的断言。
