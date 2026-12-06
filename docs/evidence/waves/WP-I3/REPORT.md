# WP-I3 报告

**WP**：WP-I3 装配树/DOF/机构（档 3，register M16 主责 + M01 crate 层推进）
**分支**：`task/WP-I3`（worktree `.worktrees/WP-I3`），基线 `master 92d26d4`
**最终代码 tip**：`be57128`（fix `f92d713` + 两次 master 合并 `6f6f6df`/`beb885b`，合并后全套证据重跑）
**报数**：`fixed = 1`（M16） / `resolved = 1`（M16） / `not_covered = 1`（M01 产品入口残留半条，crate 层推进不计 fixed）
**结论**：完成判据三条全绿、各有 proven-red；`cargo test -j 1 -p aether-assembly` 89 passed / 0 failed，基线 66 条测试名 0 缺失。

## 1. 做了什么（逐条对应 §4 动作编号）

对应 `docs/NEXT_ROUND_PLAN_V3.md` §4.5 WP-I3 行的「约束求解器、DOF 诊断、运动学」，并把 register M01 的「零件树」补上：

1. **约束求解器**（`crates/aether-assembly/src/constraint_solver.rs` + `src/dof_solver.rs`）
   - 通用最小二乘核心：Levenberg–Marquardt（阻尼 Gauss–Newton），正规方程 `(JᵀJ + λ·diag(JᵀJ))δ = −Jᵀr` 走 SVD 伪逆，秩亏（冗余约束）不会凭空产生一个方向上的解。
   - 7 种 mate（coincident points / distance / parallel axes / coincident planes / offset(plane distance) / concentric axes / angle between planes）全部给出**解析 Jacobian**；未接地零件变量为 6 维（体坐标旋转增量 + 世界坐标平移增量）。单测用中心差分 oracle 对每种 mate 校验解析 Jacobian（含收敛点附近），没有把数值差分放进产品路径。
   - 收敛判据按任务要求用**相对残差**：`max|r| / characteristic_length <= 1e-6`（`SolveOptions::relative_tolerance`）；角残差用既有 `ANGULAR_RESIDUAL_LENGTH_MM=50` 换成 mm。求解器会继续迭代到更紧的目标（1e-10 / 1e-9 mm 地板），避免「刚好压在阈值上」。
   - **不假装收敛**：不收敛一律返回 `Err(Box<SolveFailure>)`，带最后残差、每约束残差、失败种类（MaxIterations / Stalled / NoFreeVariables）、可执行 suggestion；失败时状态保留最后最优迭代供检查。全接地且违约的情况单独报 NoFreeVariables。
2. **DOF 诊断**（`src/dof_solver.rs::diagnose_dof`）
   - Jacobian 秩 = 独立约束数（不是 Grübler 算式），零空间维数 = 未约束 DOF；`remaining_dof = movable_dof − rank`。
   - 冗余：`Σ 每个 mate 自身秩 − 全局秩`；逐 mate 报 `independent_rank / rank_added / redundant`。
   - 冲突：把残差投影到 Jacobian 左零空间（`left_null_residual`），不可消除的残差按行归因到具体 mate，输出 `conflicted_mates`（含 unavoidable residual 与原因），只报跨 mate 的矛盾，不把单个 mate 的秩亏表述当作冲突。
   - 同时报 `under/over/exactly_constrained`、`free_motion_parts`（每个零件 6 个坐标方向投影到零空间）、每个 mate 的实测残差。
3. **机构运动学**（`src/mechanism.rs`）
   - 通用平面机构：`PlanarBody(x,y,θ)` + `Revolute / Prismatic / Rigid` 关节 + `MechanismDriver::Rotation`；复用同一最小二乘核心。register M16 的「写死曲柄滑块」问题由此变成「用户给 bodies/joints/driver」。
   - `dof_without_drivers` / `planar_dof` 给出 Grübler 机动度；`solve_at_driver_angle` 扫角；冲突驱动（1-DOF 环上两个独立驱动）返回失败而非假位姿，失败里仍带最后位姿。
   - 两个独立闭式 oracle：曲柄摇杆 `φ = atan2(dy,dx) ± acos(K/r)`、曲柄滑块 `x_s = a·cosθ + √(b²−a²sin²θ)`；测试里自行推导，未复用被测实现。
4. **装配树**（`src/tree.rs`）
   - product → group → part 层级；每节点 `local_transform`（4×4 行主序、平移在末列），`world_transform` 沿根路径合成；`path_ids/path_names/depth/find/node`；`flatten()` 确定 DFS 导出（path/depth/part_number/world_transform），serde 可直接序列化；重名与未知父节点显式 `Err`。
   - `from_assembly_build` 从 WP-D2 的 `build_assembly` 结果建树；`apply_assembly_poses` 把求解后的 `AssemblyGraph` 位姿写回叶子，缺零件显式报错（不静默跳过）。
5. **四件套**
   - 代码：仅 `crates/aether-assembly/**`；测试：3 个新集成测试文件 + 12 个新模块内单测；proven-red：`proven_red.json`（测试先行 commit `0de92ed`）；Gate-S 草案 + `case_change_record.json`（`tools/gate_s/**` 未改，`git diff master -- tools/gate_s` 0 行）。
   - 另加 `examples/wp_i3_measurements.rs` 量测探针，输出实测残差/位姿误差（`measured_values.log`），任何验收界被破坏即 panic。

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| # | 判据 | 实测值（证据文件） | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `dof_solver_converges_3parts`（3 件装配，残差 <1e-6，位姿与解析解 1e-6） | 初态残差 74.93 mm → 5 次迭代；相对残差 **2.13e-12**；最大残差 **3.69e-10 mm**；6 条 mate 残差最大 3.69e-10 mm；LINK-B 平移误差 3.70e-10 mm / 旋转 3.58e-11 rad，LINK-C 1.70e-9 mm / 3.47e-11 rad；解后 remaining_dof=0、无冲突（`measured_values.log`） | `cargo test -j 1 -p aether-assembly --test wp_i3_dof_solver dof_solver_converges_3parts -- --exact` | **通过**（`criteria_green.log`） |
| 2 | `dof_diagnosis_reports_degrees_of_freedom`（3 件：18−6−独立约束=实际 DOF；过约束报冲突） | 18 total − 6 grounded − 6 independent = **6 remaining**（欠约束，LINK-B/LINK-C 可动）；冲突夹具：over_constrained=true、redundancy=1、redundant_mates=[2]、conflicted_mates=[(1, 5.0mm), (2, 5.0mm)]，求解失败最后残差 5.0 mm（`measured_values.log`） | `cargo test -j 1 -p aether-assembly --test wp_i3_dof_solver dof_diagnosis_reports_degrees_of_freedom -- --exact` | **通过**（`criteria_green.log`） |
| 3 | `mechanism_kinematics_crank_rocker`（驱动角 → 从动件位姿，解析解 1e-6） | 0/37/90/143/180/217/270/330/359° 九点：摇杆角与闭式解最大误差 **2.92e-10 rad**，关节残差最大 **1.02e-8 mm**；Grübler 1→0；滑块-曲柄 prismatic 变体同样过闭式解（`measured_values.log`） | `cargo test -j 1 -p aether-assembly --test wp_i3_mechanism mechanism_kinematics_crank_rocker -- --exact` | **通过**（`criteria_green.log`） |
| 4 | 三条判据各有 proven-red（基线 master 红） | 测试先行 commit `0de92ed`；三个 target 均 `exit 101`，`error[E0432]: unresolved import aether_assembly::constraint_solver / dof_solver / mechanism / tree`（模块不存在，测试无法链接） | `cargo test -j 1 -p aether-assembly --test wp_i3_dof_solver`（mechanism/tree 同） | **通过**（`proven_red_*.log`、`proven_red.json`） |
| 5 | `cargo test -j 1 -p aether-assembly` 全绿；既有测试一个不少 | **89 passed / 0 failed**（54 unit + 13 WP-D2 + 11 WP-D3 + 5 + 3 + 3）；基线 66 条测试名 **0 缺失**，新增 23 条 | `cargo test -j 1 -p aether-assembly` | **通过**（`test_run_after_fix.log`、`test_name_ledger.txt`） |
| 6 | 门禁格式/静态（本 WP 自检，Lead 门另行复核） | `cargo fmt --all -- --check` rc=0；`cargo clippy -j 1 --workspace --all-targets -- -D warnings` rc=0 | 同左 | **通过**（`fmt_check.log`、`clippy_workspace.log`） |
| 7 | 收尾 `git merge master` 后复验 | 两次合并均 clean（`6f6f6df` ← master `0c4c9f2` WP-K5；`beb885b` ← master `7da123e` WP-I1）；合并后 assembly 套件 89 passed / 0 failed、三条判据仍 ok、fmt/clippy rc=0 | `git merge master` + 本表 1–6 命令 | **通过**（`criteria_green.log` 头部记录 tipped commit） |
| 8 | 红线 | 未放宽/未删/未跳过任何既有测试，未改容差；未碰契约文档；`tools/gate_s/**` diff 0 行；改动仅 `crates/aether-assembly/**` + `docs/evidence/waves/WP-I3/**`；未提交 master | `git diff --stat master..HEAD`、`git diff --stat master -- tools/gate_s` | **通过** |

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

测试先行 commit：`0de92ed802a98f101341a56d1ce952daa7329af6`（该 commit 只含 3 个测试文件，实现被 stash 掉后运行）。修复 commit：`f92d7138055ab1285b35e53ba585dba66f71c91a`；量测探针 commit：`f988e79`。 最终代码 tip：`be57128`（功能修复后仅删除一个未被消费的配置字段，无行为/测试变化）；以下绿证据均在最终 tip 上重跑（`criteria_green.log` 头部记录 tip）。

| 用例 | 红（`0de92ed`，exit 101） | 绿（`f92d713`） |
|---|---|---|
| `dof_solver_converges_3parts` | `E0432: unresolved import aether_assembly::constraint_solver` / `dof_solver`；`E0433: cannot find dof_solver`（基线无求解器/DOF API） | `test ... ok`，相对残差 2.13e-12（`criteria_green.log`） |
| `dof_diagnosis_reports_degrees_of_freedom` | 同上（基线无 DOF 诊断；旧 `solve_mates` 的 `dof_remaining` 只是组合计数，不算 Jacobian 秩、不定位冲突） | `test ... ok`，18−6−6=6；冲突 (1,2) 各 5.0 mm（`criteria_green.log`） |
| `mechanism_kinematics_crank_rocker` | `E0432: unresolved import aether_assembly::constraint_solver` / `mechanism`（基线只有写死曲柄滑块 `kinematics::MechanismAssembly`，无用户机构模型可驱动） | `test ... ok`，摇杆角最大误差 2.92e-10 rad（`criteria_green.log`） |

补充：新增的另外 8 条集成测试与 12 条模块单测在 `0de92ed` 上同样因模块不存在而编译红（`proven_red_full_suite.log`，exit 101）；它们不是本 WP 的三条验收判据，如实列在 `proven_red.json` 的 `additional_new_tests`。

## 4. 影响面

- **改动文件**（相对 master 的净新增，合并提交不计）：`crates/aether-assembly/src/lib.rs`（+4 行模块声明）、新增 `src/constraint_solver.rs`、`src/dof_solver.rs`、`src/mechanism.rs`、`src/tree.rs`、`tests/wp_i3_dof_solver.rs`、`tests/wp_i3_mechanism.rs`、`tests/wp_i3_tree.rs`、`examples/wp_i3_measurements.rs`；`Cargo.toml` / `Cargo.lock` 未改（复用既有 `nalgebra 0.33` / `serde`）。
- **既有测试**：未删除、未跳过、未放宽容差；66 条基线测试名全部仍在（`test_name_ledger.txt`：missing 0 / added 23）。既有 `mates::solve_mates`、`kinematics::MechanismAssembly` 的代码与语义未动，`aether-app` 的既有调用（chassis/turbo/phase6/capability-boundary 等）不受影响。
- **契约**：未触碰任何契约文档/契约 crate。
- **Gate-S**：未改 `tools/gate_s/**`（diff 0 行）；只新增 5 条草案（`gate_s_cases_draft.json`）与变更记录（`case_change_record.json`），待 gate owner 接 `assembly_solver` / `mechanism` 驱动 op 后才可入语料。
- **分支**：只在 `task/WP-I3` 提交；收尾按规矩 `git merge master` 两次（`6f6f6df` ← `0c4c9f2` WP-K5，`beb885b` ← 7da123e WP-I1），均无冲突，合并后重跑套件/判据/门禁；未提交 master。
- **环境**：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-I3`，`cargo -j 1`。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **M01 的产品入口半条未覆盖（not_covered=1）**：本 WP 补齐了 crate 层的「零件树 + 配合求解 + DOF/过约束诊断」，但 register M01 的根因「MCP joint=包围盒刚体、无约束编辑产品入口」不动：没有新增 MCP 工具、没有 DSL `joint()/mechanism()` 语法、没有前端约束编辑。需要 Lead 决定是否另立 WP 做产品接线（`aether-mcp` + `aether-lang`），或接受"库层能力已具备、产品层未暴露"的现状。
2. **M16 修复口径**：`kinematics.rs` 里旧的写死曲柄滑块未删除（`aether-app` 多处调用、删除会破坏既有测试），因此 M16 的修复是「通用用户机构能力已具备并有红→绿证据」，不是「旧路径已移除」。若 Lead 要求产品路径必须切换，需要额外的 app/MCP 改造 WP。
3. **求解器是局部迭代**：Gauss–Newton 从给定初值收敛到最近的解分支；闭合链扫角需要初值延拓（曲柄摇杆/滑块的验收测试正是这样做的），没有全局分支枚举。初始位姿离解太远时可能收敛到另一分支或不收敛（失败会带残差与建议，不会假装成功）。
4. **DOF 诊断是当前位姿的局部线性化**：秩/冲突结论对应诊断时刻的构型；角约束在 0°/180° 奇异时自动退化为 2 约束叉积形式并如实报 rank=2（`AngleBetweenPlanes` 文档已注明）。冗余 ≠ 冲突：三点定位是 9 方程定 6 DOF，诊断为 `over_constrained=true`（consistent redundancy），测试按此断言，不构造假冲突。
5. **角残差换算**沿用既有 50 mm 力臂（`ANGULAR_RESIDUAL_LENGTH_MM`）；对秩/收敛判断自洽，但报告里「mm」是等效尺度，不是真实位移误差——已在代码 doc 与 Gate-S oracle 中写明。
6. **性能未做大装配基准**：稠密 SVD，3–10 件量级实测瞬时；大规模（数十件、成百约束）未测，属 not_covered。
7. **Gate-S 五条草案待接线**：`assembly_solver` / `mechanism` 驱动 op 不在 Gate-S 现有 op 列表，草案标 `pending_gate_owner_*`，不入任何 pass/refuse 比例。
8. 量测探针（`examples/wp_i3_measurements.rs`）是证据工具而非验收判据；其输出数字在 `measured_values.log`，改动代码后需重跑，防止证据与实现漂移。
