# AETHER-CAD 深度审计整改最终验收报告

> **报告日期**：2026-12-02  
> **审计基线**：[AETHER_CAD_DEEP_ANALYSIS.md](./AETHER_CAD_DEEP_ANALYSIS.md)（2026-12-01）  
> **执行计划**：[AETHER_CAD_WORK_PLAN.md](./AETHER_CAD_WORK_PLAN.md) 与会话优化方案 `optimization_plan.md`  
> **真实性原则**：本报告仅记录实际观察到的代码修改、命令退出码、测试输出统计与本地 `exports/` 实测数据；任何未覆盖或延后项均在 §5 中明确标出，不做夸大或推论。

---

## 1. 全量最终门禁实测结果（Final Verification Pass）

在所有代码修改完成后执行的完整工作区门禁结果如下：

| 检查项 | 命令 | 结果 |
|---|---|---|
| Rust 格式检查 | `cargo fmt --all -- --check` | **通过**（退出码 `0`） |
| Rust 静态检查 | `cargo clippy --workspace --all-targets -- -D warnings` | **通过**（`0` warnings，退出码 `0`） |
| Rust 全工作区测试 | `cargo test --workspace` | **118 passed, 0 failed, 0 ignored**（退出码 `0`） |
| 前端单元测试 | `apps/workbench-ui`: `npm test -- --run` | **2 files / 45 tests passed, 0 failed** |
| 前端类型检查与构建 | `apps/workbench-ui`: `tsc --noEmit && vite build` | **通过**（`dist/assets/index-*.css` + `js` 打包成功） |
| Python CATIA 审计脚本 | `python -m py_compile scripts/catia_audit_common.py scripts/catia_import_*.py` | **通过**（退出码 `0`） |

### 各 Crate 实测用例明细（`cargo test --workspace`）

- `aether-app`（共 **28** 项通过）：
  - 库单元测试（`pose_export` + `server`）：**5 / 5**
  - `capability_boundary_eval`：**1 / 1**（`24.38s`）
  - `chassis_boundary_eval`：**1 / 1**（`184.47s`；`--release` 下 `15.43s`）
  - `golden_cad_benchmarks`：**11 / 11**（`10.32s`）
  - `industrial_stp_export_verification`：**2 / 2**
  - `phase6_app_wiring_eval`：**8 / 8**（`2.68s`）
- `aether-assembly`：**28 / 28**（`0.84s`）
- `aether-kernel`（共 **21** 项通过）：
  - 库单元测试（`hlr_drafting` 剖面切片 + `brep` 合并/体积一致性）：**3 / 3**（`8.95s`）
  - `brep_ssi_suite`：**13 / 13**（`10.52s`）
  - `step_ap242_roundtrip`：**5 / 5**（`0.43s`）
- `aether-mcp`：**27 / 27**（`0.51s`）
- `aether-lang`：**5 / 5**（`14.13s`）
- `aether-math`：**5 / 5**（`0.04s`）
- `aether-render`：**3 / 3**（`0.07s`）
- `aether-decompiler`：**1 / 1**
- `aether-contracts`：**0 / 0**

---

## 2. 整改完成项与代码/测试证据矩阵

### Phase 0 & 1（提交 `f0148eb`）：工程卫生与静默 Bug 修复
- **版本与路径可移植性**：补充 `.gitignore`（忽略 `/target/`、`/exports/`、`node_modules`、`dist`）、`LICENSE`、`README.md`、`CHANGELOG.md`、`rust-toolchain.toml`、`rustfmt.toml`、`clippy.toml`、`.github/workflows/ci.yml`；移除集成测试与脚本中的硬编码 `g:\newcad` 路径。
- **水密性与 `CHS-SIL-02`**：`exact_brep.rs` 加强 `validate_closed_manifold`；`brep.rs` 去除 `compute_mass_properties` 中的 `.abs()` 并加入 `validate_triangle_mesh_manifold`；修复 `chassis.rs` 门槛纵梁 `CHS-SIL-02` 轮廓坐标（`Z in [125, 243]`），实测恢复全部 6 个 `R=24 mm` 减重孔；`k_bool` / `k_boolean` 接线 `ERR_NO_OP_BOOLEAN` 与 `ERR_CATASTROPHIC_OVERCUT` 检查。
- **HTTP 服务加固**：`server.rs` 按 `Content-Length` 循环读取分片请求体，校验非法 JSON 返回 `400`，并限制 localhost CORS 源。

### Phase 2（提交 `cba0b41` + 本次 `step_io.rs` / `step_parser.rs` 升级）：精确 PCurve、解析体积与 AP242/FACETED 实证导出
- **CoEdge 双域 `PCurve`**：`exact_brep.rs` 实现 `project_point_to_uv`、`synthesize_pcurve_for_edge`、`populate_missing_pcurves` 与 `validate_strict_three_curve_consistency`；`class_a_surf.rs` 中 `exact_thicken_sheet_to_solid` 统一使用共享 `u_params`，消除侧壁直纹面参数失配（由 `test_thickened_sheet_ruled_side_wall_pcurves_are_parameter_consistent` 回归守护）。
- **STEP AP242 双域实体导出（`crates/aether-kernel/src/step_io.rs`）**：
  - `StepPart21Writer` 新增 2D 参数域实体输出（`write_cartesian_point_2d`、`write_direction_2d`、`write_curve_2d`、`write_pcurve`、`DEFINITIONAL_REPRESENTATION`）与 `SURFACE_CURVE` / `SEAM_CURVE` 输出。
  - `try_extract_exact_brep` 对确有解析/NURBS `ExactManifoldSolidBRep` 的实体导出 `MANIFOLD_SOLID_BREP`；对无精确表达且非纯平面的多面体网格诚实走 `write_faceted_brep_into_context` 输出 `FACETED_BREP` + `FACETED_BREP_SHAPE_REPRESENTATION` + `POLY_LOOP`。
- **STEP 解析器加固（`crates/aether-kernel/src/step_parser.rs` & `tests/step_ap242_roundtrip.rs`）**：
  - 支持带引号保护的 `/* ... */` 注释剥离（`strip_step_comments`）、ISO 10303-42 `$` 默认省略轴矢量（`parse_axis2_placement_3d`）、圆弧/椭圆弧局部参数区间 `[t_start, t_end]` 重构、`SURFACE_CURVE` / `SEAM_CURVE` / `PCURVE` 还原，以及 `FACETED_BREP` + `POLY_LOOP` 读回。
  - `step_ap242_roundtrip.rs` 新增 3 个往返用例（总 `5/5` 通过）：覆盖周期缝边 `SEAM_CURVE` + `PCURVE` 严格三曲线一致性校验、多面体 `FACETED_BREP` 无 `MANIFOLD_SOLID_BREP` 伪标及外部 AP214 `$` + 注释解析。
- **HLR 真实剖面切片（`crates/aether-kernel/src/hlr_drafting.rs`）**：
  - 将 `AnalyticalHlrEngine::export_section_cut_svg` 的包络盒矩形占位替换为真实三角面片-平面 `Z = section_z_mm` 求交、闭环拼接与 `fill-rule="evenodd"` 剖面填充，新增单元测试 `hlr_drafting::tests::test_export_section_cut_svg_slices_actual_non_rect_mesh_loops`。

### Phase 3（提交 `0e2a630`）：MCP 24 工具去伪与诚实返回
- 移除全局伪造兜底 `default_fallback_snapshot()` 与 8 处静默 mock 回落。
- 新增 `honesty.rs`、`section.rs`、`surfaces.rs`、`catalog.rs`，为全部 24 个工具提供统一 `tool / supported / status / source` 信封（`27/27` 测试通过）。

### Phase 4 & 5（提交 `5272b6b`）：装配求解、真实干涉、体素 FEA 与轴向 DFM
- `mates.rs` 改为诚实迭代（`solve_mates(0, ...)` 不再伪收敛），增加 `CoincidentPlanes`、`DistancePoints`、`AngleBetweenPlanes`、DOF/过约束报告及 **containment**（射线奇偶点在内包干涉）与共面接触重叠检测。
- `kinematics.rs` 修复滑块世界坐标/运动轴；`fea_lite.rs` 增加基于真实三角占据率的分层弹簧网格 PCG 求解；`dfm.rs` 基于真实孔轴向测算深径比与薄壁破穿检查（`28/28` 测试通过）。

### Phase 6（未提交基线接管 + 本次多体串联与实证导出）：应用层参数化、多体非固定约束、求解后导出与扫掠验真
- **参数结构体线程化**：`ChassisSpec`、`PorscheSpec`、`TurbofanSpec` 直接驱动几何尺寸、减重孔数量/半径与叶片数量（由 `phase6_app_wiring_eval` 8 项测试直接验证）。
- **多体非固定配合链**：
  - `chassis.rs`：4 角转向节/立柱 → 轮毂轴承 → 制动盘共 **8 个非固定零件**构成 2 级链条（含右舵/右轮 `Rz(180°)` 反向局部轴向映射），14 步迭代收敛至 `6.104e-4 mm`，`dof_remaining=-8`。
  - `porsche911.rs`：4 角制动盘 → 轮辋 → 轮胎共 **8 个非固定零件**构成 2 级链条（其中左前轮施加双级种子偏差），14 步收敛至 `9.766e-4 mm`，`dof_remaining=-8`（48 自由度 − 56 约束自由度）。
  - `turbofan_engine.rs`：N1 主轴 → 3 个轴承内圈 + `Fan_Hub_Disk_Slotted` → `Nose_Intake_Spinner` 共 **5 个非固定零件**，14 步收敛至 `7.816e-4 mm`，`dof_remaining=-5`。
- **求解后位姿导出**：`pose_export.rs` 的 `step_instances_from_solved_poses` 与 `PoseExportAudit` 证明三大总装导出均为求解后位姿（最大种子纠偏量分别为 `20.616 mm` / `23.195 mm` / `20.880 mm`，重放误差 `max_translation_err = 0.000e0 mm`）。
- **非恒 0 动力学扫掠**：前悬架 90mm 跳动穿越轮罩内衬真实 Z 区间（`Front_Damper_Body_LH` 最小间隙 `15.82 mm`）；涡扇 N1 72 方位角叶尖间隙考虑离心伸长 `1.140 mm`、公差叠算 `0.75 mm` 及机匣椭圆度（最小运行间隙 `26.03 mm @ 190.0°`），并叠加 36 步 3D 旋转叶片顶点机匣检查（`verify_fan_blade_vs_cowl_3d_overlap`）。

### Phase 7 & CATIA 门禁脚本（提交 `9f3b996` + 本次 `scripts/catia_audit_common.py`）
- `apps/workbench-ui` 补齐 `postcss.config.js`、`backendClient.ts`、`VITE_USE_MOCK=1` 显式开关与 45 个 Vitest 用例。
- `scripts/catia_audit_common.py` 与 `scripts/catia_import_{porsche911,turbofan,chassis}.py` 增加 `MANIFOLD_SOLID_BREP` / `FACETED_BREP` / `PCURVE` 统计与体积偏差门禁（解析件 `<= 0.5%`，自由曲面/多面体 `<= 1.0%`，任一失败 `sys.exit(1)`）。

---

## 3. `exports/` 重建实测台账（release CLI 生成）

| 总装 | 实例 / 唯一件 | 水密性 | 独立 `.stp` 统计（`audit_step_file`） | 求解与位姿导出指标 |
|---|---|---|---|---|
| **Porsche 911 (992)** | `37 / 23` | `true` | `18 MANIFOLD_SOLID_BREP` + `5 FACETED_BREP`；`848 PCURVE`、`394 SURFACE_CURVE`、`30 SEAM_CURVE` | `14 iters`, res `9.766e-4 mm`, `dof_remaining=-8`, 纠偏 `20.616 mm` |
| **CFM56-7B Turbofan** | `104 / 26` | `true` | `22 MANIFOLD_SOLID_BREP` + `4 FACETED_BREP`；`5,372 PCURVE`、`2,561 SURFACE_CURVE`、`125 SEAM_CURVE` | `14 iters`, res `7.816e-4 mm`, `dof_remaining=-5`, N1 间隙 `26.03 mm @ 190.0°`, 纠偏 `23.195 mm` |
| **992 Chassis** | `73 / 33` | `true` | `17 MANIFOLD_SOLID_BREP` + `16 FACETED_BREP`；`1,132 PCURVE`、`482 SURFACE_CURVE`、`84 SEAM_CURVE` | `14 iters`, res `6.104e-4 mm`, `dof_remaining=-8`, 跳动间隙 `15.82 mm`, 纠偏 `20.880 mm` |
| **82 件合计** | `214 / 82` | `all=true` | **`57 MANIFOLD_SOLID_BREP` + `25 FACETED_BREP`**；`7,352 PCURVE`、`3,437 SURFACE_CURVE`、`239 SEAM_CURVE` | 0 静/动干涉（含 992 外覆件装车比对 `0` 穿插） |

---

## 4. 关键对照：整改前 vs 整改后

| 审计问题 | 2026-12-01 基线 | 2026-12-02 整改后实测 |
|---|---|---|
| STEP `FACETED_BREP` | `0 / 82`（多面体误标为 `MANIFOLD_SOLID_BREP`） | **`25 / 82`** 诚实导出 `FACETED_BREP` + `POLY_LOOP` |
| STEP `PCURVE` / `SEAM_CURVE` | `0`（仅 3D 边） | **`7,352 PCURVE` / `3,437 SURFACE_CURVE` / `239 SEAM_CURVE`**（全 82 件汇总） |
| `CHS-SIL-02` 门槛梁 | 丢 6 个减重孔且 Z 翻转 | 恢复 6× `R=24 mm` 孔，精确 B-Rep 显式断言通过 |
| HLR 剖面图 SVG | `bbox` 硬编码单矩形占位 | 真三角网格 `Z` 切面闭环求交 + `evenodd` 剖面填充 |
| MCP 24 工具 | 7 假桩 / 8 静默 Mock 回落 | 全 24 工具带 `source/supported`，`27/27` 结构+功能测试 |
| 装配非固定件数 | 每总装 0–1 个活动件 | 底盘 8 件 / 992 车身 8 件 / 涡扇 5 件多级链路求解 |
| 工作区测试规模 | 52 测试、前端 0 用例 | **118 Rust 测试 + 45 前端测试**（共 163 项全绿） |

---

## 5. 诚实未竟边界与外部环境依赖（Explicit Gaps & Deferred Scope）

1. **`18_Rear_Upright_LH` 三角网边界告警**：CLI 与 `chassis_boundary_eval` 运行期仍输出 `Watertight warning on '18_Rear_Upright_LH': tri_boundary=3`（已诚实出口为 `FACETED_BREP`，未掩盖）。
2. **CATIA V5 实机 COM 重跑未在本次自动执行**：本工作区已完成 Python CATIA 审计脚本及体积门禁逻辑编写与 `py_compile` 语法检查，但本次运行环境未启动本机 CATIA V5 COM 执行 `.CATPart`/`.CATProduct` 实机回读，故本次未产生新的 CATIA 体积差实机截图/JSON。
3. **Phase 5.2 高阶几何与 DSL 能力（按当前迭代范围明确保留在后续演进清单）**：
   - `aether-kernel/src/exact_boolean.rs`：复杂多轴铸锻件与自由曲面间的通用全解析 NURBS-NURBS SSI 修剪仍按边界回退到水密多面体 + `FACETED_BREP`。
   - `aether-kernel/src/healing.rs`：尚不包含真实滚球（rolling-ball）G2 UV 参数域边界自动裁剪与全 B-Rep 拓扑缝合。
   - `aether-kernel/src/sdf.rs`：`generate_lattice_infill_mesh` 仍为体素单元边界四边面抽取，尚未升级为 Marching Cubes / Dual Contouring 等值面重构。
   - `aether-lang/src/evaluator.rs`：支持标量/向量参数求值、草图与增量缓存，但尚未支持跨实体名称（`Expr::Ident`）的通用 CSG 图引用。
   - `aether-render`：离屏渲染器当前为 CPU 光栅四象限图合成，`naga` 负责 WGSL 着色器校验而非实时 GPU 光栅管线。
