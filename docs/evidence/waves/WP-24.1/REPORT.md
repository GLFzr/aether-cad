# WP-24.1 报告

> 通用 CSR 矩阵（`1×1`/`3×3`）、稳态/瞬态热传导与单向热-结构耦合、TNP `PersistentId` 面边界条件。
> 基线 `master @ d31ecfe`；分支 `task/wp-24-1`；写域：`crates/aether-fea/src/fem/{assembly,mod,thermal}.rs`、`crates/aether-fea/tests/**`、`docs/evidence/waves/WP-24.1/**`。

## 1. 做了什么（逐条对应 §4 动作编号）

**(a) Proven-Red 先行**（`proven_red.json`，4 条，见 §3）。两条新能力测试目标在基线 `d31ecfe` 上因 API 不存在而 `E0432` 红；一条真实行为红（同一存储边界条件在参数编辑后失效，`InvalidInput("surface traction on the +X plane at 100 mm matched no boundary face ...")`）；一条 3×3 位级回归锁在基线上先录制黄金值。

**(b) `BlockSparseMatrix` 泛化**（`fem/assembly.rs`）：存储改为 `BlockDof::{Scalar, Vector3}` + `Vec<f64>` 扁平块（块内行主序），新增 `build_scalar_conduction`（`K_ab = Σ k·V·∇N_a·∇N_b`）、`build_scalar_capacity`（一致质量，`∫N_aN_b = V/20·(1+δ_ab)`）、`add_scaled`（要求同稀疏结构，用于 `C/Δt + K`）与 `dof_count`。`build`/`from_parts`/`scalar_nonzeros`/`diagonal`/`matvec`/`build_isotropic` 的签名与**既有 3×3 浮点运算顺序逐位保持不变**（见 §2 的位级证据）。

**(c) TNP 面边界条件**（`fem/mod.rs`）：新增 `PersistentFace`（非零 `u64`，``{:#018x}`` 显示）、`FaceTopology`（由 `FaceMetadataContract` 通道 + 体包围盒构造，默认定位带 `1e-5·对角线`）、`ResolvedFace`（面→网格边界三角形/节点/面积）、`FaceDirichlet`（逐分量固定）、`FaceTraction`、`FaceBoundaryConditions` 与 `solve_linear_static_faces`。解析规则严格：名字必须在**本次** build 的 metadata 中**唯一**存在、面必须是 `Plane`、三角形须共面且在面 bbox 内、选中面积与 metadata 面积相对误差 ≤ 1%；任一不满足 → `Err` **点名该面**，绝不退回平面/包围盒/空选择。`Plane` 仅作为既有二次四面体基准的**遗留**选择器保留（`quadratic.rs`/`benchmark.rs` 不在写域）。

**(d) 热分析**（新文件 `fem/thermal.rs`）：`ThermalMaterial`、`ThermalBoundaryConditions`（面 Dirichlet 温度、体积热源 `Uniform`/`SpatiallyVarying(fn)`、节点热流、面热流）、`solve_steady_conduction`、`solve_transient_conduction`（后向 Euler：`(C/Δt+K)T_{n+1}=f+C/Δt·T_n`，`C` 为一致容量，非零 Dirichlet 通过 lifting `T=g+u` 施加）、`solve_thermoelastic_static`（`f_th=Σ V BᵀDε_th`，`ε_th=αΔT[1,1,1,0,0,0]`，回采 `σ=D(ε_total−ε_th)`，并单独输出 `element_thermal_strain`/`element_mechanical_strain`）。稳定性/精度依据写在模块文档：对每个 `Kφ=λCφ, λ≥0` 放大因子 `1/(1+Δtλ)≤1`，**无条件稳定（L-稳定）**，无 CFL 限制；时间一阶、空间二阶（由 §2 实测趋势证实）。

**(e) 纯函数**：三个求解入口均为同步纯函数（无 `spawn`、无 I/O、无全局状态），供 WP-19.1 的 `jobs.rs` 直接包入异步作业；**未触碰 `aether-app`**。

## 2. 完成判据自检（解析式与实测值并列）

误差定义：`rel = max_i |数值_i − 解析_i| / 温标`（热）/ `αΔT·L` 或 `σ·L/E`（位移）。所有解析式在测试中**独立写出**，不读取实现内部常量。

| 判据 | 解析式 | 实测 | 命令/证据 | 结论 |
|---|---|---|---|---|
| 稳态一维（两级网格） | `T(x)=T_hot−(T_hot−T_cold)·x/L`，`T_hot=400 K`、`T_cold=300 K`、`L=100 mm` | 网格①28 节点：`max|ΔT|=1.927e-11 K`，`rel=1.93e-13`；网格②145 节点：`max|ΔT|=4.898e-9 K`，`rel=4.90e-11` | `wp24_1_thermal` / `thermal_evidence.log` | **通过**（< 0.5%，实际为舍入底） |
| 稳态非多项式源 + 网格收敛 | `q'''=q0·cos(πx/L)`，`q0=0.02 W/mm³`，`A=q0L²/(kπ²)=405.284 K`，`T(x)=A[cos(πx/L)−1+2x/L]` | layers 8/16/32（52/100/196 节点）：`rel=7.770e-2 / 1.251e-2 / 2.003e-3`；逐级比 **6.21 / 6.25** | 同上 | **通过**（最细 0.20% < 0.5%；二阶以上收敛） |
| 瞬态（平板级数解） | `T(x,t)=T_b+(T_i−T_b)Σ_{n odd} 4/(nπ)·sin(nπx/L)·exp(−n²π²αt/L²)`，`T_i=400 K`，`T_b=300 K`，`α=k/(ρc)=13.846 mm²/s`，`t=50 s` | (16 层,Δt=0.25)：`rel=2.899e-3`；(32 层,Δt=1/0.5/0.25)：`2.220e-3 / 9.491e-4 / 3.606e-4`；网格 16→32 比 **8.04**；时间步减半比 **2.34**（≈一阶） | 同上 | **通过**（最细 3.61e-4 < 0.5%；时间一阶） |
| 瞬态稳定性（大 `Δt`） | 无 CFL：任意 `Δt>0` 均有界 | `Δt=20 s × 10 步（200 s）`：全场温度始终在 `[300,400] K`，逐样本最大值单调不增 | 同上 | **通过** |
| 自由热膨胀 | `u=αΔT·(x,y,z)`，`α=1.2e-5 /K`，`ΔT=100 K` → 端面 `u_x=0.12 mm` | 端面 `u_x=0.120000000 mm`；全场最大 `rel=2.980e-12`；`max|σ|=1.036e-8 MPa`（`EαΔT=252 MPa` 的 4e-11） | 同上 | **通过**（< 1e-6） |
| 轴向约束热应力 | `σ_xx=−EαΔT=−252 MPa`，`σ_yy=σ_zz=0`，`u_y=(1+ν)αΔT·y=0.0156 mm`（y=10） | `σ_xx=−251.999999998 MPa`（`rel=2.63e-11`）；侧向应力 `rel=2.85e-11`；`u_y=0.015600000 mm`（`rel=1.58e-11`） | 同上 | **通过**（< 1e-6） |
| TNP 面载荷·参数编辑 | 同一存储 BC：100 mm 建 → 120 mm 重建；`σ=10 MPa`，端面 `10×10 mm`，`u_x=σL/E` | 100 mm：面积 `100.000000000 mm²`，`u_x=4.690296e-3 mm` vs `4.761905e-3`（**rel 1.504e-2**）；120 mm：面积 `100.000000000 mm²`，`u_x=5.628951e-3 mm` vs `5.714286e-3`（**rel 1.493e-2**）；两次反力均为 `1000 N` | `wp24_1_face_binding_edit` / `face_binding_after.log` | **通过**（同一 TNP 名绑定同一端面；2% 带宽为夹持端边界层） |
| TNP 逐分量约束精确性 | 仅法向约束三面 + 端面拉伸：`u_x=σx/E`，`u_y=−νσy/E`，`u_z=−νσz/E` | 位移 `rel=7.428e-14`，应力 `rel=1.907e-12`，施加载荷 `1000 N`，选面 `100.000000 mm²` | `wp24_1_tnp_faces` / `tnp_faces_evidence.log` | **通过** |
| TNP 显式拒绝 | 未知名 / 曲面 | 未知：`persistent face 0xdeadbeef0badf00d is not present in this build's face metadata (6 faces): ... refused instead of falling back to a coordinate plane`；曲面：`... is a Sphere face; ... refuses to approximate a curved face by a plane or by its bounding box` | 同上 | **通过** |
| 3×3 路径行为不变 | 基线 `d31ecfe` 的 IEEE-754 输出 | `matrix_scalar_nonzeros=414`、`iterations=7`、`relative_residual=0x3d1c9634425758d0`、`strain_energy=0x3fdadc83153a13fa`、`max_von_mises=0x40241d44160dcc0d`，24 个位移位型与 36 个应力位型全部 `to_bits()` 相等 | `wp24_1_csr_invariance` / `csr_invariance_after.log` | **通过** |
| 两构建 | — | default：**49 passed / 0 failed**；`--no-default-features`：**49 passed / 0 failed** | `cargo_test_{default,no_default_features}.log` | **通过** |
| 全工作区 | — | **168 套件 / 1084 passed / 0 failed**（W3 台账 1067 + 本 WP 新增 17） | `cargo_test_workspace.log` | **通过** |
| fmt / clippy | — | `cargo fmt --all -- --check` 无 diff；两构建 `clippy --all-targets -- -D warnings` 均 exit 0 | `fmt_check.log`、`clippy_*.log` | **通过** |

> 为什么稳态线性与轴拉/热应力能到 `1e-11` 量级：精确解是线性位移/温度场，而线性四面体对线性场是**精确插值**（patch test），剩余误差只来自 PCG 的 `1e-11` 相对残差与舍入。非多项式源与瞬态才承担“收敛阶”证据。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

基线 `HEAD = d31ecfe4759f11385c8366fe96aecd12fc44a45f`，红测文件由本分支首个提交 `7f36c2c` 记录（跑红时在工作树中、尚未提交）。`RUST_TEST_THREADS=1 cargo test -j 1 -p aether-fea --test <target>`：

| # | 用例 | 修复前 | 修复后 |
|---|---|---|---|
| 1 | `stored_end_face_binding_survives_a_length_parameter_edit` | exit 101：`InvalidInput("surface traction on the +X plane at 100 mm matched no boundary face of the mesh; a load that applies nothing is refused ...")` —— 存储的 `Plane(x=100)` 在 120 mm 重建体内变成内部平面 | exit 0：同一测试名改用 TNP 名，两个 build 都选中 100 mm² 端面 |
| 2 | `wp24_1_tnp_faces`（3 用例） | exit 101：`error[E0432]: unresolved imports aether_fea::fem::{solve_linear_static_faces, FaceBoundaryConditions, FaceTopology, PersistentFace}` | exit 0：3 passed |
| 3 | `wp24_1_thermal`（7 用例） | exit 101：`error[E0432]: unresolved imports ... {solve_steady_conduction, solve_transient_conduction, solve_thermoelastic_static, ThermalMaterial, ...}` | exit 0：7 passed |
| 4 | `wp24_1_csr_invariance`（位级锁） | exit 0：先在基线录制黄金值（414/7/24+36 位型） | exit 0：泛化后逐位相等 |

红测原文：`proven_red_face_binding.log`、`proven_red_tnp_faces.log`、`proven_red_thermal.log`；修复后：`face_binding_after.log`、`tnp_faces_evidence.log`、`thermal_evidence.log`、`csr_invariance_after.log`。`proven_red.json` 记录退出码与输出摘要。

## 4. 影响面

- **改动文件**：`crates/aether-fea/src/fem/assembly.rs`（泛化 CSR + 两个标量装配 + `add_scaled` + 4 个单元测试）、`crates/aether-fea/src/fem/mod.rs`（TNP 类型/解析/面求解器 + `solve_linear_static` 拆出 `check_dirichlet`/`finish_solution`，3×3 算术路径逐行保留）、`crates/aether-fea/src/fem/thermal.rs`（新，稳态/瞬态/热弹性）、`crates/aether-fea/tests/wp24_1_{csr_invariance,tnp_faces,thermal,face_binding_edit}.rs`、`docs/evidence/waves/WP-24.1/**`。
- **未触碰**：`aether-contracts`（只读使用 `FaceMetadataContract.persistent_id`/`SurfaceTypeTag`，未加字段）、根 `Cargo.toml/lock` 与 `aether-fea/Cargo.toml`（`aether-contracts` 本来已是依赖）、`aether-app`/`aether-mcp`、`mesher/**`、`tet_mesh.rs`、`tri_mesh.rs`、`quadratic.rs`、`benchmark.rs`、`tools/gate_s/**`、前端。
- **既有测试**：未改动任何既有测试与期望值；`wp_i9_fea.rs` 5 个用例全绿（悬臂梁收敛判据不受影响）。
- **能力增量 API**（都在 `aether_fea::fem::*` 下，未改 `lib.rs` 的再导出清单）：`PersistentFace`、`FaceTopology`、`ResolvedFace`、`FaceDirichlet`、`FaceTraction`、`FaceBoundaryConditions`、`solve_linear_static_faces`、`ThermalMaterial`、`ThermalBoundaryConditions`、`ThermalDirichlet`、`VolumetricHeatSource`、`SurfaceHeatFlux`、`InitialTemperature`、`TransientSettings`、`ThermalSolution`、`TransientThermalSolution`、`ThermoelasticMaterial`、`ThermoelasticSolution`、`solve_steady_conduction`、`solve_transient_conduction`、`solve_thermoelastic_static`。
- **实现中自查出的缺陷（已修）**：面牵引最初把**整面面积**用于每个三角形（端面被加载 2×，实测 2000 N / 位移 2×），改为逐三角形面积 `t·A_tri/3` 后回到 1000 N；这条被 `normal_only_face_constraints...` 的 `1000 N` 断言与 1e-13 级位移误差锁住。
- **判据口径**：`0.5%` 是“相对温标”的 L∞ 节点误差；`1e-6` 是热膨胀位移/应力的相对误差。两者均在测试中同时打印解析值与实测值，并由断言强制。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **曲面 TNP 面不支持**：`FaceTopology::resolve` 只解析 `Plane` 面，`Cylinder/Cone/Sphere/Torus/Nurbs` 显式 `UnsupportedGeometry`（点名面与类型）。若后续要在孔壁加载/约束，需要新的“曲面→三角形”定位规则（半径+轴向区间），属新 WP。
2. **共面多面歧义未自动检测**：定位用“平面 + 面 bbox + 面积一致性”，若同一平面上有两块互不包含但 bbox 相交的面，可能选到不属于该名的三角形集合；面积检查能挡住多数情况，但不是严格判定。根治需要网格三角形→B-Rep 面 id 的溯源（`TessellatedSolidContract.triangle_face_ids` 在 `TriMesh`/`TetMesh` 中丢失，改 `mesher`/`tet_mesh.rs` 超出本 WP 写域）。**建议 Lead 决策**：是否在 WP-24.3 通用剖分器里保留面 id 溯源。
3. **二次四面体路径仍是 `Plane`**：`quadratic.rs` 不在写域，`solve_linear_static_quadratic` 未接 TNP；面 BC 只在 4 节点线性四面体路径可用。若基准必须用二次单元加载，需要后续 WP。
4. **瞬态边界条件是时不变的**：`ThermalDirichlet` 温度、热源、面热流都按常数处理（lifting 场常量预先合成）。时变载荷/温度未实现。
5. **无对流/辐射**：只有 Dirichlet 温度、体积/节点/面热流；Robin 边界与辐射未做。
6. **单向耦合**：温度→位移，位移不回馈温度（模块文档明说），非双向多物理场。
7. **定位带默认 `1e-5·体对角线`**：对 f32 来源的网格足够（100 mm 体 → 1e-3 mm），但极薄特征（< 1e-3 mm）可能被带内误选；可用 `FaceTopology::with_tolerance_mm` 收紧，测试覆盖的是 mm 级零件。

**三数**（口径：fixed = 本 WP 交付的能力增量条数；resolved = proven-red 中由红转绿的用例数；not_covered = 上面 1–6 条未覆盖面，第 7 条为已知参数化风险不计入）：**fixed = 4，resolved = 3，not_covered = 6**。
