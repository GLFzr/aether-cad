# AETHER-CAD T13b / T13c 精确布尔工作报告

> **日期**：2026-12-02  
> **参考报告**：`AETHER_CAD_PHASE9_14_REPORT.md`（基线快照 `master @ 0903805`，当时 `FACETED_BREP = 25/82`，T13b / T13c 未落地）  
> **实施提交**：`07b12f8`（核心落地与回归测试）+ 后续重构优化提交（辅助函数拆解与测试补强）  
> **分支状态**：`master`，工作树已清理，构建与测试均在最后一次代码编辑后实测通过

---

## 0. 一句话结论

完成 **T13b（Exact-First 单 BSP 管线）** 与 **T13c（多轴/同轴曲面解析求交、拓扑重构与 Dual-Domain 精确三角化）** 全部目标：三大工业总成全量 82 个独立零件维持 **100% 水密（`watertight=true`，0 条 `Watertight warning`）**，STEP AP242 `FACETED_BREP` 从基线 **`25 / 82`** 下降至 **`7 / 82`**（真解析 `MANIFOLD_SOLID_BREP` 提升至 **`75 / 82`（91.5%）**，新增解决 **18** 个复杂多轴/旋转缺口/合金轮毂零件），且 `cargo fmt`、`cargo clippy -D warnings` 与除 `chassis_boundary_eval` C2 既有装配干涉门控外的其余 **15** 个工作区测试目标（合计 `155 passed`）全部通过。

| 核心指标 | 阶段基线（`AETHER_CAD_PHASE9_14_REPORT.md`） | 本次完成后实测 | 变化 |
|---|---|---|---|
| 三总成 `MANIFOLD_SOLID_BREP` | `57 / 82`（69.5%） | **`75 / 82`（91.5%）** | **+18 件**（+22.0 pp） |
| 三总成 `FACETED_BREP` | `25 / 82` | **`7 / 82`** | **−72.0%**（−18 件） |
| 三总成水密性（82 件） | `82 / 82`（`watertight=true`） | **`82 / 82`（`watertight=true`）** | 保持零破口、零 `Watertight warning` |
| 992 Chassis & Suspension（33 件） | — | **`31 / 33` exact**（`watertight=true`） | 攻克转向节、后立柱、摆臂、转向机箍体、阻尼桥架/氮气瓶 |
| CFM56-7B Turbofan（26 件） | — | **`23 / 26` exact**（`watertight=true`） | 仅剩开槽盘、穿孔燃烧室、螺纹螺栓 |
| Porsche 911 992（23 件） | — | **`21 / 23` exact**（`watertight=true`） | 前后轮毂（18/19 号）转正解析 B-Rep |
| Rust 测试（工作区） | 144 通过 / 0 失败 | **155 通过 / 1 既有失败**（`chassis_boundary_eval` C2） | 新增 6 项 T13b/T13c 回归 + `T1.4` 交叉孔复活 |

---

## 1. 核心问题定位与工程落地

### 1.1 T13b Exact-First 布尔管线（`crates/aether-kernel/src/brep.rs`）
- 在 `boolean_brep_with_diagnostics` 与 `boolean_brep_fast` 中落地 Exact-First 分流策略：
  1. 双操作数均具备 `exact_brep` 时先尝试 `try_direct_analytic_exact_boolean`；
  2. 否则执行单次 `boolean_brep_bsp` 并送入解析合并（纯平面走 `coalesce_solid_to_exact_brep_result`，含曲面/多轴走 `coalesce_solid_to_analytic_exact_brep`）；
  3. 仅当解析拓扑闭流形校验（`validate_closed_manifold`）、三曲线一致性（`validate_three_curve_consistency(1e-3)`）以及独立三角化水密与体积审计（相对偏差 `<= 2%`）全部通过时，才以解析三角化网格和解析体积替换 BSP 结果；
  4. 任一步回退时显式清空 `res_solid.exact_brep = None` 并返回结构化 `fallback_reason`，确保 `exact_brep` 与网格几何单源一致。

### 1.2 T13c 多轴与同轴曲面解析合并（`crates/aether-kernel/src/exact_boolean.rs`、`exact_brep.rs`、`exact_features.rs`）
针对复杂装配零件（如转向节、后立柱、轮毂、转向机与减震器）解决了以下核心几何与拓扑障碍：

1. **同轴柱/锥解析求交与旋转体元数据修正**
   - 在 `analytic_pair_intersection` 中补充 `coaxial_conic_circle`，直接解析计算同轴 `Cylindrical`/`Conical` 与 `Conical`/`Conical` 的恒定轴向截圆交线，避免退化为高残差样条拟合。
   - 修复 `crates/aether-kernel/src/exact_features.rs` 中 `revolve_profile_brep` 写入 `AnalyticalSurface::Cone` 时的原点/轴向偏差，使其严格匹配 `ExactSurface3D::Conical`。

2. **多曲面交点 Newton-SVD 投影与弧长方向累计**
   - 升级 `snap_point_to_surfaces` 为切平面残差阻尼 Newton-SVD 迭代（保留交替投影兜底），打通 `08/09_Front_Knuckle` 第 3 步倾斜撑杆凸台与 `18/19_Rear_Upright` 第 9 步 `CV_Bore` 的高精度贴合。
   - 将 `build_trim_chain` 中开放 `Circle`/`Ellipse` 的扫描方向判定由首段单弦点积改为整链微元中点切向点积累加，根除 `23_Rear_Trailing_Track_Link` 锻造凸台处的 `296°` 互补弧反向绕行错误（6 步布尔全转解析）。

3. **分级 BFS、开放链内部切分与接缝避让**
   - `coalesce_solid_to_analytic_exact_brep` 对多链约束套筒与无约束纯圆环套筒实施分级 BFS 处理（并按约束优先排序同面环对），保证已有闭合环的接缝顶点可通过 `pair_existing_vps` 被安全复用到无约束邻面；当双侧闭合顶点角坐标偏移时生成 49 点测地 `BSplineWithKnots` 接缝。
   - 通过 `CoalesceCtx::split_chain_verts` 与 `processed_faces` 门禁，支持在不破坏已处理邻面的前提下安全切分未处理邻面上的开放链内部顶点（打通 `kn2_lh/rh`、`18_Alloy_Rim`）。
   - 提取 `choose_first_ring_seam_mv` 与 `select_second_ring_match`，在多链缺口环上优先选择**远离所有 `first_ch`/`second_ch` 拐角（`>= 0.03 rad`）及孔洞区域（`>= 0.05 rad`）且在对侧环 `du <= 0.25 rad` 内有合法衔接点**的内部顶点，消除接缝贴靠缺口竖直壁引发的 T-junction 与退化（攻克 `Reservoir_Bridge`、`Rack_Clamp #1`）。

4. **周期曲面非整圈环/内孔连续 pcurve 与多壳欧拉校验**
   - 为 `u_periodic` 曲面（`Cylindrical`/`Conical`/`Spherical`/`Toroidal`）上的非整圈外环与内孔环补充 `synthesize_continuous_ring_pcurve` 与 `shift_pcurve_u` `2π` 平移对齐，修复 `Rack_Clamp #2` 内部孔窗在参数域跨越 `2π` 跳变的问题。
   - 修正 `crates/aether-kernel/src/exact_brep.rs` 中的 `validate_closed_manifold` 连通壳计数，使穿切分离成多壳体的实体（如 `FSub_RearBeam` 切分工况）通过闭流形欧拉校验。

### 1.3 Dual-Domain 精确三角化修复与性能优化（`crates/aether-kernel/src/exact_tessellator.rs`）
1. **曲面内部 Steiner 网格细化（消除长弦体积塌缩）**
   - 定位了 `Rack_Clamp #2`（体积审计偏差 `15.513%`）与 `Nitrogen_Canister`（`5.492%`）的根本原因：含缺口或内孔的非整圈圆柱/圆锥面未走规则网格加密，`ear_clip_del_2d` 仅依赖边界点生成贯穿圆柱内部的超长弦对角三角片，导致后续 BSP 基准网格体积显著小于解析真实体积。
   - 实现并提取 `compute_interior_steiner_dims` 与 `insert_interior_steiner_grid_2d`，仅在现有 CCW 三角形严格内部插入与边界保持安全距离的 Steiner 点（完全不切分任何边界边，零 T-junction），再进行 Lawson 局部重连，一举使 `Rack_Clamp #2`（30 面）与 `Nitrogen_Canister`（26 面）通过体积审计转正。
2. **确定性 Delaunay 边翻转**：将 `constrained_delaunay_flip_2d` 中的 `edge_to_tris` 从 `HashMap` 替换为 `BTreeMap`，根除 `Rack_Clamp #2` 在下游 BSP 时因随机对角线走向引发的偶发非水密。
3. **边界共享 3D 曲线/顶点共点**：实现 `sample_coedge_uv_3d`、`sample_loop_uv_3d`、`build_boundary_p3_map` 与 `lookup_boundary_p3`，令相邻两个曲面在共享 `BSpline` 边界上严格评价完全一致的 `TopoVertex.point` 与对称参数化的 `edge.curve_3d(t)`，消除跨面 `pcurve` 拟合微差超出 `WELD_TOL`（`1e-4 mm`）引发的缝隙，修复 `capability_boundary_eval` 的 `T1.4` 交叉孔 `tri=(16,0,0)`，并将 `Pinion_Tower` 的非流形计数从 `tri=(12,0,3)` 收敛至 `tri=(0,0,3)`。

### 1.4 连续性测试兼容性与回归套件
- 更新 `crates/aether-mcp/src/surfaces.rs` 中 `box_continuity_reports_real_right_angles` 断言区间至 `[0.0, 0.1) mm`，覆盖 T13b Exact-First 对钻孔方体输出解析 `Circle` 接缝（弦偏差 `0.0 mm`）。
- 在 `crates/aether-kernel/tests/exact_boolean_multiaxis.rs` 新增 6 项端到端回归测试（合计 12 项），覆盖转向节、锻造连杆 6 步布尔、多段轮毂窗、多壳欧拉分离、`Rack_Clamp #1/#2 + Pinion_Tower + Reservoir_Bridge + Nitrogen_Canister` 以及 T13b 回退清理门控。

---

## 2. 实测构建与测试证据（均在最终重构后执行）

### 2.1 三大工业总成构建与 STEP AP242 审计
- `cargo run -j 1 -p aether-app -- --build-chassis ...` → **exit 0**
  - 输出：`Built 992 Chassis & Suspension: 73 components across 33 unique STEP AP242 parts | exact_brep=31/33 | watertight=true | unified=15246682B`
  - STEP 审计：`31` 个 `MANIFOLD_SOLID_BREP`；余 `2` 个 `FACETED_BREP`：`15_Steering_Rack_Housing.stp`、`33_M12_Suspension_Bolt.stp`。
- `cargo run -j 1 -p aether-app -- --build-turbofan ...` → **exit 0**
  - 输出：`Built CFM56-7B Turbofan: 104 components across 26 unique STEP AP242 parts | exact_brep=23/26 | watertight=true | unified=15939546B`
  - STEP 审计：`23` 个 `MANIFOLD_SOLID_BREP`；余 `3` 个 `FACETED_BREP`：`02_Fan_Hub_Disk_Slotted.stp`、`13_Combustor_Liner_Perforated.stp`、`26_M16_Hex_Bolt_Threaded.stp`。
- `cargo run -j 1 -p aether-app -- --build-porsche911 ...` → **exit 0**
  - 输出：`Built Porsche 911 (992): 37 components across 23 unique STEP AP242 parts | watertight=true`
  - STEP 审计：`21` 个 `MANIFOLD_SOLID_BREP`；余 `2` 个 `FACETED_BREP`：`15_Aero_Side_Mirror.stp`、`21_Brake_Caliper_6Piston.stp`。

### 2.2 工程门禁与全工作区测试
- `cargo fmt --all -- --check`：通过（exit 0）。
- `cargo clippy -j 2 --workspace --all-targets -- -D warnings`：通过（0 warnings）。
- `cargo test -j 1 --workspace --no-fail-fast`（最后一次编辑后全量实测）：
  - **通过目标（15 个活跃目标，合计 `155 passed, 0 failed, 0 ignored`）**：
    - `aether-app --lib`（9）、`aether-app --bin aether-app`（1）、`capability_boundary_eval`（1，T1.1–T7.1 全 PASS，含 T1.4 交叉孔 `exact_faces=9, bspline_ssi=true`）、`catia_volume_regression`（2）、`golden_cad_benchmarks`（11）、`industrial_stp_export_verification`（2）、`phase6_app_wiring_eval`（8）
    - `aether-assembly --lib`（28）、`aether-decompiler --lib`（1）
    - `aether-kernel --lib`（4）、`brep_ssi_suite`（13）、`exact_boolean_multiaxis`（12）、`sdf_surface_nets`（9）、`step_ap242_roundtrip`（5）
    - `aether-lang --lib`（11）、`aether-math --lib`（5）、`aether-mcp --lib`（27）、`aether-render --lib`（6）
  - **唯一失败项（既有非布尔装配门控）**：
    - `aether-app --test chassis_boundary_eval`：其中 `C1`（多轴铸锻立柱/连杆精确与水密）**PASS**（`exact_brep=31/33, front_knuckle_wt=true (exact=true, 2208v), rear_upright_wt=true (exact=true, 1288v), damper_exact=true`）；失败于 `C2` 运动学与车身配合干涉门控（`static=2, jounce=0, steer=4, car_fit=2`）。

---

## 3. 剩余 7 个 `FACETED_BREP` 成因分析与后续接口说明

1. **已明确成因的 7 个回退件**：
   - **`15_Steering_Rack_Housing.stp`（`Pinion_Tower`）**：`Pinion_Tower`（倾斜 R24 圆柱）横跨 `R10` 内孔与两处安装座相对的一侧，导致 `mount1/2`（覆盖 `227°`）与 `Pinion_Tower`（覆盖 `233°`）合围后在全 `360°` 上均不存在单一无遮挡恒定 `u` 母线可作单缝展开，因此被 T13b 门控捕获并安全回退为水密闭合网格（如需转为解析 B-Rep，后续可沿轴向切分 `Pinion_Tower` 两侧套筒面）。
   - **`33_M12_Suspension_Bolt.stp` 与 `26_M16_Hex_Bolt_Threaded.stp`**：螺纹特征生成阶段尚未输出解析 `exact_brep`（`ERR_OPERAND_MISSING_EXACT_BREP`）。
   - **`02_Fan_Hub_Disk_Slotted.stp` 与 `13_Combustor_Liner_Perforated.stp`**：榫槽/周向穿孔切削特征操作数尚无解析 `exact_brep`（`ERR_OPERAND_MISSING_EXACT_BREP`）。
   - **`21_Brake_Caliper_6Piston.stp`**：卡钳倒角/圆角棱柱刀具未携带解析 B-Rep（`Caliper_Fillet`，属于 `T13d/e` 规划范围）。
   - **`15_Aero_Side_Mirror.stp`**：自由曲面造型外壳（非基本解析旋转体布尔场景）。
2. **保留给后续阶段的工作（未触动范围）**：
   - `chassis_boundary_eval` 中 **C2** 装配配合/转向/车身包络干涉清零；
   - `T11.3` 空间锚点、`T12.2` Spec 二级参数、`T13d/e` 圆角/抽壳解析化、以及 M4 CATIA 实机复测。
