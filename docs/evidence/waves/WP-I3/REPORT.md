# WP-I3 报告（rev3 — 审查修复后）

**WP**：WP-I3 装配树/DOF/机构（档 3，register M16 主责 + M01 crate 层推进）
**分支**：`task/WP-I3`（worktree `.worktrees/WP-I3`），基线 `master 92d26d4`
**最终证据树**：`e8a79ad`（merge master `df80327`、`c8d1e3f`；代码 = fix `f92d713` + review-fix `81d97ba` + rustfmt `f6767b8`；所有绿证据在该合并树重跑）
**评审**：独立审查 `rev-i3` 于 `08e03d2` 出报告（`docs/evidence/waves/WP-I3/REVIEW.md`）：判定「有条件可信」——三条判据为真绿，但有 1 条记账阻塞（P1-1）+ 3 条 P2 语义/写回缺陷 + 相对残差判据缺绝对界（P2-4）。rev3 按 Lead 裁定修完记账与 P2-1…P2-4，并补行为级 red。
**报数（rev3，Lead 口径）**：`fixed = 1`（crate 层能力：约束求解器 / DOF 诊断 / 通用机构 / 装配树已实现并通过判据）/ `resolved = 0`（M16 仍 open：产品端 `aether-mcp::aether_simulate_mechanism_motion` 与 app 仍走旧写死 `kinematics::MechanismAssembly`，新通用机构 crate 外零消费者）/ `not_covered = 1`（产品入口接线：MCP/HTTP joint/mechanism + app 换用新机构，需另立接线 WP I3b）。
**结论**：三条完成判据仍全绿且各有 red（编译级 + 行为级）；审查 P2 全部修复并有行为 red→green；assembly 套件 **95 passed / 0 failed**（基线 66 条测试名 0 缺失）；fmt/clippy 绿。

## 1. 做了什么（逐条对应 §4 动作编号）

对应 `docs/NEXT_ROUND_PLAN_V3.md` §4.5 WP-I3 行的「约束求解器、DOF 诊断、运动学」，并把 register M01 的「零件树」补上（rev1/rev2），rev3 处理独立审查的 1 条记账 + 3 条 P2 + 绝对界：

1. **约束求解器**（`src/constraint_solver.rs` + `src/dof_solver.rs`）
   - Levenberg–Marquardt（阻尼 Gauss–Newton），正规方程走 SVD 伪逆，秩亏不造解；7 种 mate 全部解析 Jacobian（单测用中心差分 oracle 校验，含收敛点附近）。
   - **收敛判据（rev3 起）**：相对残差 `max|r| / characteristic_length <= 1e-6` **且** 绝对残差 `max|r| <= 1e-6 mm`（`SolveOptions::absolute_tolerance_mm`，`is_converged` 单一入口）。rev3 前只有相对界，大特征长度下 0.25 mm 绝对残差可被 2.5e-7 相对残差放行（review P2-4）。
   - **不假装收敛**：不收敛返回 `Err(Box<SolveFailure>)`，带最后残差、每约束残差、失败种类（MaxIterations / Stalled / NoFreeVariables / **AmbiguousDirection**）、可执行 suggestion；失败时保留最后最优迭代。
   - **方向语义（rev3，P2-1）**：`CoincidentPlanes` / `PlaneMateDistance` 与 legacy `mates.rs` 对齐——两法向必须**反平行**（dot = −1）。叉积块无法区分 ±，rev3 增加反平行方向行（`L·(1 + na·nb)`，零残差只在反平行支；解上是驻点，不增加约束秩）；装配恰好从平行侧开始时，180° 翻转属**离散选择**，直接返回 `AmbiguousDirection`（含原因/建议），不再静默收敛到 dot=+1。`ParallelAxes` / `ConcentricAxes` 的 ± 双向是**有意语义**，已在文档与测试中明确。
   - **角约束奇点（rev3，P2-2）**：`AngleBetweenPlanes` 目标 0°/180° 是方向性请求（无符号夹角无法区分平行/反平行）→ 显式 `AmbiguousDirection`；一般目标若初始恰好平行/反平行（标量角残差梯度为零的驻点）→ 同样显式 `AmbiguousDirection`；诊断 `notes` 逐条给出原因。正常一般目标仍用解析梯度求解。
2. **DOF 诊断**（`src/dof_solver.rs::diagnose_dof`）
   - Jacobian 秩 = 独立约束数；零空间 = 未约束 DOF；冗余 = Σ每 mate 自身秩 − 全局秩；冲突 = 残差投影到左零空间后按行归因到具体 mate（只报跨 mate 矛盾）。
   - rev3 增加方向/角奇点 `notes`（`AmbiguousDirection` 的静态诊断说明）。
3. **机构运动学**（`src/mechanism.rs`）
   - 通用平面机构（`Revolute / Prismatic / Rigid` + `Rotation` driver），复用同一最小二乘核心；`dof_without_drivers` / `planar_dof`；冲突驱动/不可达驱动角返回失败并保留最后位姿。
   - 闭式 oracle：曲柄摇杆 `φ = atan2(dy,dx) ± acos(K/r)`、曲柄滑块 `x_s = a·cosθ + √(b²−a²sin²θ)`（测试自行推导）。
4. **装配树**（`src/tree.rs`）
   - product → group → part 层级；local/world 变换合成；`path/depth/find/flatten` 查询与 serde 导出；重名/未知父节点显式 `Err`。
   - **rev3 修复（P2-3）**：`apply_assembly_poses` 把 graph 的**世界**位姿写回叶子时，经父链逆变换转成 **parent-relative local**（`local = parent_world⁻¹ · world`）；非刚体父变换显式 `Err`。rev3 前嵌套叶会把世界位姿写进 local（实测世界位姿 (10,0,0) 被写成 (10,0,100)）。
5. **四件套**：代码（仅 `crates/aether-assembly/**`）+ 测试（3 个集成文件 + 12 模块单测）+ proven-red（编译级 `0de92ed`→`f92d713`；行为级 P2 `22a0940`→`81d97ba`）+ Gate-S 草案/`case_change_record`（`tools/gate_s/**` 0 改动）。另有量测探针 `examples/wp_i3_measurements.rs`（rev3 扩到 P2 场景）。

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| # | 判据 / 检查 | 实测值（证据文件） | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `dof_solver_converges_3parts` | 初态 74.93 mm → 5 次迭代；相对残差 **2.13e-12**、最大残差 **3.69e-10 mm**；LINK-B/LINK-C 位姿误差 3.7e-10 mm / 3.6e-11 rad、1.7e-9 mm / 3.5e-11 rad | `cargo test -j 1 -p aether-assembly --test wp_i3_dof_solver dof_solver_converges_3parts -- --exact` | **通过**（`criteria_green.log`） |
| 2 | `dof_diagnosis_reports_degrees_of_freedom` | 18 − 6 grounded − 6 independent = **6 remaining**；冲突夹具 over=true、redundancy=1、conflicted=[(1,5.0mm),(2,5.0mm)]，求解 Err 残差 5.0 mm | 同 target，改名 | **通过** |
| 3 | `mechanism_kinematics_crank_rocker` | 9 个驱动角，摇杆角与闭式解最大误差 **2.34e-12 rad**，关节残差最大 7.9e-11 mm；Grübler 1→0 | `--test wp_i3_mechanism mechanism_kinematics_crank_rocker -- --exact` | **通过** |
| 4 | 三条判据 proven-red | **编译级**：测试先行 `0de92ed` 三个 target 全 exit 101（`E0432 unresolved import`）；**行为级（rev3 新增，回应 review P3-1）**：P2 回归测试在 `22a0940`（旧实现）上 5 条 behavioral FAILED（见 §3） | 见 §3 | **通过** |
| 5 | `cargo test -j 1 -p aether-assembly` 全绿；既有测试一个不少 | **95 passed / 0 failed**（54 unit + 13 WP-D2 + 11 WP-D3 + 10 dof + 3 mechanism + 4 tree）；基线 66 条测试名 **0 缺失**、新增 29 条 | `cargo test -j 1 -p aether-assembly` | **通过**（`test_run_after_fix.log`、`test_name_ledger.txt`） |
| 6 | 审查 P2-1：平面 mate 方向语义 | 倾斜 0.4 rad（dot=+0.921）→ 解后 **dot = −1.000000000**、残差 4.16e-15 mm、7 次迭代；恰好平行起点 → 显式 `AmbiguousDirection`（含原因/建议）；`ParallelAxes` 双向语义有测试钉住 | `--test wp_i3_dof_solver coincident_planes_enforce_antiparallel_normals` / `parallel_axes_mate_allows_either_direction` | **通过** |
| 7 | 审查 P2-2：角约束奇点 | 目标 0° 从反平行起点 → **显式 `AmbiguousDirection`**（rev3 前初始残差 6.1e-15 被当满足）；目标 180° 同理；一般目标 63° 从平行起点 → 显式 singular/ambiguous；诊断 notes 亦报 | `--test wp_i3_dof_solver angle_mate_at_singular_targets_is_reported_ambiguous` / `angle_mate_singular_start_is_named_not_generic_stall` | **通过** |
| 8 | 审查 P2-3：嵌套装配树写回 | 求解世界位姿 (10,0,0) → 叶子 local **[10,0,−100]**、合成 world **[10,0,0]**（rev3 前 world=(10,0,100)）；非刚体父链显式 `Err` | `--test wp_i3_tree assembly_tree_nested_leaf_write_back_uses_parent_frame` | **通过** |
| 9 | 审查 P2-4：相对+绝对双界 | 1e6 mm 特征长度、0.5 mm 矛盾：相对 2.500e-7（<1e-6）但绝对 0.25 mm → **Err(Stalled)** 且原因点名 absolute bound；`SolveOptions::absolute_tolerance_mm` 默认 1e-6 | `--test wp_i3_dof_solver relative_residual_cannot_mask_an_absolute_violation` | **通过** |
| 10 | 门禁格式/静态 | `cargo fmt --all -- --check` rc=0；`cargo clippy -j 1 --workspace --all-targets -- -D warnings` rc=0 | 同左 | **通过**（`fmt_check.log`、`clippy_workspace.log`） |
| 11 | 收尾 merge master 后复验 | 两次合并均无冲突：`1f4dfdf` ← `df80327`（K5/I1/I6 等）、`e8a79ad` ← `c8d1e3f`（gate-s v3 用例更新）；合并后 assembly 套件 95/0、三判据 ok、P2 回归 14/0、fmt/clippy rc=0 | `git merge master` + 本表命令 | **通过** |
| 12 | 红线 | 未放宽/未删/未跳过既有测试、未改容差；未碰契约；`tools/gate_s/**` diff 0 行；改动仅 `crates/aether-assembly/**` + `docs/evidence/waves/WP-I3/**`；未提交 master | `git diff --stat master..HEAD`、`git diff master..HEAD -- tools/gate_s` | **通过** |

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

**(a) 三条完成判据 — 编译级 red→green**（测试先行 commit `0de92ed`，实现被 stash；修复 `f92d713`）：

| 用例 | 红（`0de92ed`，exit 101） | 绿（`f92d713`） |
|---|---|---|
| `dof_solver_converges_3parts` | `E0432: unresolved import aether_assembly::constraint_solver / dof_solver` | `test ... ok`，相对残差 2.13e-12 |
| `dof_diagnosis_reports_degrees_of_freedom` | 同上（基线无 DOF 诊断；旧 `solve_mates` 的组合计数不算 Jacobian 秩） | `test ... ok`，18−6−6=6；冲突 (1,2) 各 5.0 mm |
| `mechanism_kinematics_crank_rocker` | `E0432: unresolved import ...::mechanism`（基线只有写死曲柄滑块） | `test ... ok`，摇杆角最大误差 2.3e-12 rad |

**(b) 审查 P2 行为级 red→green**（测试先行 commit `22a0940`，修复 `81d97ba`；日志 `proven_red_p2.log`）：

| 用例 | 红（`22a0940`，行为错误） | 绿（`81d97ba`） |
|---|---|---|
| `coincident_planes_enforce_antiparallel_normals` | `dot = 1`（收敛到平行支，与 legacy −1 相反） | dot = −1.000000000，残差 4.16e-15 mm |
| `angle_mate_at_singular_targets_is_reported_ambiguous` | `solver unexpectedly reported success`（0° 目标在反平行起点被当满足，初始残差 6.123e-15） | 显式 `AmbiguousDirection` |
| `angle_mate_singular_start_is_named_not_generic_stall` | `solver unexpectedly reported success`（63° 目标从平行起点被判 0 残差） | 显式 singular/ambiguous |
| `relative_residual_cannot_mask_an_absolute_violation` | 相对 2.5e-7 通过判据，绝对残差 0.25 mm 被放行 | Err 且原因点名 absolute bound |
| `assembly_tree_nested_leaf_write_back_uses_parent_frame` | world 位姿 (10,0,0) 写成 world (10,0,100) | local [10,0,−100] / world [10,0,0] |
| 控制 `parallel_axes_mate_allows_either_direction` | 绿（有意双向语义） | 绿 |

## 4. 影响面

- **改动文件**（相对 master 净新增）：`crates/aether-assembly/src/{lib,constraint_solver,dof_solver,mechanism,tree}.rs`、`tests/wp_i3_{dof_solver,mechanism,tree}.rs`、`examples/wp_i3_measurements.rs`。`Cargo.toml` / `Cargo.lock` 未改。
- **rev3 变更点**：`SolveOptions` 新增 `absolute_tolerance_mm`（默认 1e-6，收敛需相对+绝对双界）；`SolveFailureKind` 新增 `AmbiguousDirection`；`CoincidentPlanes`/`PlaneMateDistance` 新增反平行方向行（行数 4→5，语义与 legacy 对齐）；`AngleBetweenPlanes` 0°/180° 与奇异起点改为显式拒绝；`AssemblyTree::apply_assembly_poses` 改为父链逆变换写回 local；新增 `invert_rigid_transform`。既有 `mates::solve_mates` 与 `kinematics::MechanismAssembly` 未动，`aether-app` 既有调用不受影响。
- **既有测试**：未删除、未跳过、未放宽容差；66 条基线测试名全部仍在（`test_name_ledger.txt`：missing 0 / added 29）。rev3 只修改本 WP 自有的 2 个测试文件（新增回归 + rustfmt，无断言变化）。
- **契约**：未触碰。**Gate-S**：`tools/gate_s/**` diff 0 行；草案更新（绝对界断言 + 2 条 S 类歧义/绝对界用例）仍标 pending。
- **分支**：只在 `task/WP-I3` 提交；收尾两次 `git merge master`（`1f4dfdf` ← `df80327`，K5/I1/I6；`e8a79ad` ← `c8d1e3f`，gate-s v3 用例）均无冲突，合并后重跑；未提交 master。
- **环境**：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-I3`，`cargo -j 1`，rustc 1.99.0。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **M16 记账（Lead 已裁定口径）**：`fixed=1（crate 层能力）/ resolved=0（M16 仍 open）/ not_covered=1（产品入口接线）`。M16 的登记证据 E36 是产品工具 `aether_simulate_mechanism_motion`，本分支未改 `aether-mcp`/`aether-app`，新通用机构 API 在 crate 外零消费者；旧写死 `kinematics.rs` 保留（app 多处依赖）。**需另立接线 WP（建议 I3b）**：MCP/HTTP joint/mechanism 工具 + `aether-app` 换用新机构 + （可选）`aether-lang` joint/mechanism 语法；完成前 register M16 应保持 open。
2. **M01 的产品入口半条仍未覆盖（not_covered 同一项）**：crate 层零件树/配合求解/DOF 诊断已具备，但 MCP joint 仍是 bbox 刚体、无约束编辑产品入口；与 I3b 合并处理。
3. **求解器是局部迭代**：Gauss–Newton 从给定初值收敛到最近分支；闭合链扫角需初值延拓（验收测试如此）；初始位姿过远可能收敛到另一分支或不收敛（失败带残差与建议，不假装成功）。
4. **DOF 诊断是当前位姿的局部线性化**；冗余 ≠ 冲突（三点定位 9 方程定 6 DOF，诊断为 consistent over-constraint）；角约束 0°/180° 现为显式 `AmbiguousDirection`（用户应改用 parallel/plane mate），一般目标奇异起点同样显式拒绝——这是**有意的不支持**，已在代码 doc、诊断 notes 与 Gate-S 草案写明。
5. **平面/轴 mate 方向语义**：平面类（coincident/offset）强制反平行（legacy 一致）；轴类（parallel/concentric）保持 ± 双向（CAD 常规语义），两者差异已写入文档并有测试。
6. **性能未做大装配基准**：稠密 SVD，3–10 件量级瞬时；数十件/成百约束未测——这是**未测风险**（不计入 not_covered 计数）。
7. **Gate-S 7 条草案仍 pending**：driver 缺 `assembly_solver` / `mechanism` op，草案不计入任何 pass/refuse/lie 比例。
8. **审查 P3 残余**：P3-2（`remaining_dof == total − grounded − independent` 是定义式，承重断言是硬编码 6 与 free-motion 交叉校验）、P3-3（性能未测改成风险而非 not_covered）已在本文修订；P3-5（characteristic length 随 bbox/坐标放大）已由绝对界兜底（P2-4）。
