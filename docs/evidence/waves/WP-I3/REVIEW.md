# WP-I3（装配树/DOF/机构；register M16 主责 + M01 crate 层）独立审查报告

> 审查人：`rev-i3`（独立审查代理，无项目历史记忆；不认识作者）。
> 审查对象：`task/WP-I3` @ **`08e03d2`**（代码 tip `be57128`；已 merge master `7da123e`；master 当前 `79b76c8`；merge-base = `7da123e`）。
> `git diff master...HEAD --stat` = 24 files / +5337 / −0：仅 `crates/aether-assembly/**`（4 新模块 + lib.rs +4 行、3 个新集成测试、1 个量测 example）与 `docs/evidence/waves/WP-I3/**`。
> 审查方式：只读仓库 + 复跑判据 + 临时改码做破坏性验证 + 仓库外临时探针；**未提交、未改产品代码/测试**（临时改动全部 `git checkout` 还原，临时探针文件已删除；写入本 REVIEW 之前 `git status --short` 为空）。
> 复跑/探针日志在仓库外：`G:/newcad/target/tmp/review_i3/`（`full_suite.log`、`criteria_rerun.log`、`mutation*.log`、`probe.log`、`probe_fmt.log`、`restore_clippy.log`、`clippy2.log`、`full_suite_restored.log`），不属于交付物。
> 环境：MSYS2 bash，`cargo -j 1`，`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-I3`，`RUST_TEST_THREADS=1`，OCCT_ROOT 同任务书。

---

## ① 判定：**有条件可信**

**三条完成判据是本审查亲手复跑出来的真绿，死代码/硬编码/返回初值三种造假路径都被破坏性验证证伪；89 passed 与 66→89 台账独立复算成立；越界与既有测试改动为零。核心代码能力（LM 求解器、Jacobian 秩 + 左零空间 DOF 诊断、通用平面机构）是真实实现。**

但本 MR 不能直接按“全部可信”签字，原因按严重度：

1. **M16 的 `fixed = 1` / `resolved = 1` 在产品语义上不成立（P1）**：M16 的原始证据 E36 就是 MCP 工具 `aether_simulate_mechanism_motion` 回写死曲柄滑块；本分支没有改 `aether-mcp`/`aether-app`，产品端仍只走旧 `kinematics::MechanismAssembly`，新通用机构 API 在 crate 外**零消费者**。REPORT §5.2 已如实披露“旧路径未移除、需要额外 app/MCP 改造”，但报数仍写 fixed=1/resolved=1，且 register M16 仍是 `status_now:"open"`。这是记账口径问题，不是隐瞒，但必须 Lead 裁定（见 ⑥-1）。
2. 新模块中发现 **3 条未覆盖的真实语义/写回缺陷**（都不影响三条判据，但影响“M01 crate 层能力已具备”的可信度）：平面类 mate 的法向方向二义（实测收敛到与 legacy `mates.rs` 相反的 +1，见 ③/④ P2-1）、`AngleBetweenPlanes` 0°/180° 奇点把“反平行”当“0° 满足”（P2-2）、嵌套装配树叶子的位姿写回 world/local 混用（P2-3）。
3. 分支落后当前 master 两个提交（`7da123e..79b76c8`，改的是 `aether-kernel/persistent_id.rs` + WP-I1 证据），**Lead 合并门必须在再 merge 后的树上重跑**（本报告 89 passed 只在当前 merge-base 树上验证）。

### 1.1 根因/诚实性判定（逐条）

| 主张 | 结论 | 证据 |
|---|---|---|
| 约束求解器真解得位姿，不是把初始猜测原样返回 | **成立**。三件装配初态最大残差 74.93 mm（identity 姿态），解后与独立构造的解析位姿差 3.7e-10 mm / 3.6e-11 rad；把 `max_iterations` 改成 1 即红（③-M1） | `crates/aether-assembly/src/constraint_solver.rs:215-389`；`tests/wp_i3_dof_solver.rs:106-171`；量测 example 输出 |
| 残差计算正确 | **成立（有一处尺度口径 caveat）**：逐行 `abs`、逐 group 取 max、`relative = max|r| / characteristic_length`；`characteristic_length = 最大件 bbox 对角线（≥1 mm）`。本 fixture 的 173.2 mm 与日志 2.133e-12 自洽；**但 API 的收敛判据只有相对残差**，大件时 `1e-6` 允许的绝对残差会放大（P2-4） | `constraint_solver.rs:180-208,274-355`；`dof_solver.rs:468-478`；`tests/wp_i3_dof_solver.rs:125-134` |
| 不收敛返回 Err + 最后残差，不假收敛 | **成立**：`MaxIterations / Stalled / NoFreeVariables` 三类失败均带最后残差、逐约束残差、reason、suggestion；冲突/全接地/不可达驱动角测试钉住 | `constraint_solver.rs:240-266,336-388`；`tests/wp_i3_dof_solver.rs:294-350,386-403`；③-M1 实测 |
| DOF 诊断的秩/左零空间冲突定位是真算，不是硬编码 | **成立**：`matrix_rank` 用 SVD，`left_null_residual` 投影到左零空间，逐 mate 报 `independent_rank / rank_added / redundant`，冲突行归因到 mate；硬编码秩或关掉冲突输出都会红（③-M2a/M2b） | `dof_solver.rs:671-879`；`constraint_solver.rs:423-537`；`tests/wp_i3_dof_solver.rs:174-290` |
| 机构运动学用同一求解器解，不是拿闭式解当答案 | **成立**：`PlanarMechanism::solve` 走 `crate::constraint_solver::solve`；闭式解只出现在测试/量测 example；把实现改成“返回驱动角 + 伪造 0 残差”后摇杆角断言红（③-M3） | `mechanism.rs:256-289,438-589`；`tests/wp_i3_mechanism.rs:88-194`；③-M3 |
| 曲柄摇杆 9 个角度覆盖非平凡区间 | **成立**：0/37/90/143/180/217/270/330/359°，量测误差最大 2.916e-10 rad；分支靠首点锁死并在后续角度保持，扫角用上一角度解做初值延拓（REPORT §5.3 已披露） | `tests/wp_i3_mechanism.rs:112-122,153-193`；`measured_values.log:39-49` |
| 旧写死 `kinematics.rs` 未删、产品仍用旧实现 | **如实披露，但等于 M16 产品缺陷未修**：旧模块与调用点全在（`kinematics.rs:79,123`；`aether-app/src/chassis.rs:1276`、`turbofan_engine.rs:1672`；`aether-mcp/src/tools.rs:2294`），register M16 `status_now:"open"` / `coverage:"none"`；新 `mechanism` 在 crate 外无调用者 | `REPORT.md:71`；`docs/evidence/plan_audit/register.json:799-813`；`docs/evidence/independent_audit/CAPABILITY_AUDIT.md:121,673` |
| `not_covered = 1`（MCP joint/约束编辑、DSL joint 语法）如实 | **成立**。`git diff master...HEAD --name-status` 无 `aether-mcp`/`aether-lang`；DSL 无 joint/mechanism 语法；MCP 仍是 bbox 刚体 + 写死曲柄滑块 | `REPORT.md:70`；diff；`crates/aether-mcp/src/tools.rs:302-311,2249-2300` |
| Gate-S 5 条草案 pending 诚实 | **成立**。5 条全部 `instrumentation_status = pending_gate_owner_*`，明确写明 driver 缺 op、不得计入任何 pass/refused 比例；`tools/gate_s/**` diff 0 行；`case_change_record` `approved_by = NOT YET APPROVED` | `gate_s_cases_draft.json:9-13,41-44,73-76,103-106,128-131`；`case_change_record.json:5-6`；`git diff 7da123e HEAD -- tools/gate_s` 空 |
| 未放宽断言/删测试/越界 | **成立**。既有测试文件 0 改动（diff 只有 3 个 `A` 新测试文件）；66 条基线测试名独立复算 0 缺失；契约/`tools/gate_s`/`Cargo.*` 0 改动；改动仅允许范围 + 本波证据 | `git diff --name-status master...HEAD`；`git diff 0de92ed HEAD -- crates/aether-assembly/tests/` 空；本审查用日志独立 comm 复算 |

---

## ② 判据复跑表（本审查实测）

| # | 判据 / 检查 | 命令 | 实测 | 结论 |
|---|---|---|---|---|
| 0 | 默认 assembly 套件 | `cargo test -j 1 -p aether-assembly` | **89 passed / 0 failed / 0 ignored**（54 unit + 13 WP-D2 + 11 WP-D3 + 5 + 3 + 3；Doc-tests 0）；RC=0 | 与报告一致（`full_suite.log`） |
| 1 | `dof_solver_converges_3parts` | `cargo test -j 1 -p aether-assembly --test wp_i3_dof_solver dof_solver_converges_3parts -- --exact` | **1 passed / 0 failed**，RC=0 | 通过 |
| 2 | `dof_diagnosis_reports_degrees_of_freedom` | 同上（改测试名） | **1 passed / 0 failed**，RC=0 | 通过 |
| 3 | `mechanism_kinematics_crank_rocker` | `cargo test -j 1 -p aether-assembly --test wp_i3_mechanism mechanism_kinematics_crank_rocker -- --exact` | **1 passed / 0 failed**，RC=0 | 通过 |
| 4 | 量测探针与证据数字漂移 | `cargo run -j 1 -q -p aether-assembly --example wp_i3_measurements` | 与 `measured_values.log` **逐位一致**：5 iterations、相对残差 2.133258e-12、最大残差 3.694911e-10 mm、LINK-B 3.695451e-10 mm / 3.575586e-11 rad、LINK-C 1.696490e-9 mm / 3.473115e-11 rad；DOF 场景 18−6−6=6、冲突 (1,5.0)(2,5.0)；9 角最大误差 2.916e-10 rad | 证据未漂移（`probe_fmt.log`） |
| 5 | 基线测试名一个不少 | 从 `baseline_suite_master.log` / `test_run_after_fix.log` 提取名字后 `comm -23` | **base=66 unique / green=89 unique / missing=0**（独立复算，不依赖作者台账） | 与 `test_name_ledger.txt` 一致 |
| 6 | proven-red 出处 | `git log/rev-list --parents`；`git diff 0de92ed HEAD -- tests/` | `0de92ed` 父 = 基线 `92d26d4`，只加 3 个测试文件（+1011 行）；测试内容与该 commit **完全相同**（后续无改动）；`f92d713` 父 = `0de92ed`（+2919 行，5 个 src 文件） | 红→绿 commit 链自洽（但红是编译级，见 P3-1） |
| 7 | 证据 tip 与代码一致性 | `git diff --stat be57128 HEAD -- crates/ tools/`；`git show be57128` | HEAD 比 `be57128` 只多 2 个 docs 提交；代码 0 差异；`be57128` 仅删 4 行**从未被读取**的 `SolveOptions.rank_relative_tolerance` 字段（`f92d713` 中只有声明/默认值，无使用点） | 无行为变化，证据可对应当前代码 |
| 8 | 格式/静态 | `cargo fmt --all -- --check`；`cargo clippy -j 1 -p aether-assembly --all-targets -- -D warnings` | 均 **RC=0** | 通过（workspace clippy 未重跑，见 ⑤） |

**独立复跑结论：三条判据与 89/0、量测数字、测试名台账、proven-red 出处全部与 REPORT 一致，无数字漂移。**

---

## ③ 破坏性验证记录（全部已还原；还原后复绿）

所有改动均在 `crates/aether-assembly/src/{constraint_solver,dof_solver,mechanism}.rs`，用 `git checkout --` 还原后 `git status --short` 为空。

| ID | 破坏方式 | 预期 | 实测（日志） | 结论 |
|---|---|---|---|---|
| M1 | `SolveOptions::default().max_iterations` 80 → **1** | 三件装配残差/收敛断言红 | **RC=101**：`dof_solver_converges_3parts` FAILED，panic 于 `tests/wp_i3_dof_solver.rs:120`（`.expect` 收到 `Err`）：`kind: MaxIterations, iterations: 1, max_residual_mm: 7.888775`，相对残差 4.555e-2；不是假 Ok | 求解器需要多步真迭代 ✅ |
| M2a | DOF 诊断 `independent_constraints = matrix_rank(&jacobian, …)` → `graph.mates.len()`（硬编码组合计数） | 3 件 DOF 用例红 | **RC=101**：`assert_eq!` 于 `tests/wp_i3_dof_solver.rs:201` 失败，`left: 2, right: 6` | 秩是真 Jacobian 秩，不是 mate 计数 ✅ |
| M2b | 冲突输出 `if conflicting_rows.len() >= 2` → `if false && …`（硬编码“永不报冲突”） | 过约束冲突用例红 | **RC=101**：panic 于 `tests/wp_i3_dof_solver.rs:269`：`both distance mates must be reported as conflicting, got []` | 左零空间冲突定位是真算的 ✅ |
| M3 | `PlanarMechanism::solve` 改成“把驱动角写进输入姿态 + 伪造全 0 `ResidualSummary` 报告收敛”，完全不走求解器 | 闭式解断言红 | **RC=101**：panic 于 `tests/wp_i3_mechanism.rs:35`：`rocker angle: angle error 7.68085417036263e-1 rad > 1e-6 (actual 1.1, expected 1.868085417036263)` | 机构运动学确实经求解器，闭式解 oracle 是真断言 ✅ |
| 恢复 | `git checkout --` 三个文件 | 三判据 + 全套复绿 | 三判据各 1 passed RC=0；全套 **89 passed / 0 failed**（`full_suite_restored.log`）；`git status --short` 空 | 恢复完成 ✅ |

**独立探针（仓库外临时测试文件 `zz_review_probe.rs`，跑完已删除；输出 `probe.log`）**：这不是破坏性改码，是对 ④ 中 P2 缺陷的独立复现。

| 探针 | 结果 | 含义 |
|---|---|---|
| CoincidentPlanes，沿用 legacy `mates.rs::test_coincident_planes_mate_flips_and_flushes` 夹具（板初始绕 x 倾斜 0.4 rad） | 新求解器 `Ok`：`dot(na,nb)=+1.000000`，残差 7.66e-13 mm，`plate_z=20.000000`；legacy 该测试断言 `dot(na,nb)=-1`（`mates.rs:1144-1148`） | 新旧实现落到**相反法向**的合法零残差点；新求解器不区分平行/反平行（P2-1） |
| AngleBetweenPlanes `angle_deg=0`，初始法向已反平行 | 初始残差 **6.123e-15 mm**，`solve_ok=true`，实际夹角 **π rad** | 0° 目标在 180° 起始被当作已满足（P2-2） |
| 树 product→group(z+100)→part，`graph` 中零件世界位姿 (10,0,0)，`apply_assembly_poses` 后 | 叶子 `world_transform` 平移 = **(10,0,100)**，而非 graph 位姿 (10,0,0) | 嵌套叶子把“世界位姿”写进“局部变换”（P2-3） |

---

## ④ 问题清单（按严重度；文件:行号）

### P1（合并前必须由 Lead 裁定/改报数）

**P1-1 M16 `fixed=1 / resolved=1` 在产品语义上不成立（记账 overclaim，不是隐瞒）**
- 报数：`docs/evidence/waves/WP-I3/REPORT.md:6`（`fixed = 1`（M16）/ `resolved = 1`（M16））；披露：`REPORT.md:24,71`。
- M16 的登记证据就是产品工具：`docs/evidence/independent_audit/CAPABILITY_AUDIT.md:121,673`（`aether_simulate_mechanism_motion` → stroke 80 / 13 clashes），`docs/evidence/deep_test/DEEP_TEST_MATRIX.md:449,472`。
- 该工具与 app 调用点在本分支 **0 改动**：`crates/aether-mcp/src/tools.rs:302-311`（工具 schema）、`:2294`（仍调 `step_crank_slider_and_detect_clash`）；`crates/aether-app/src/chassis.rs:1276`、`turbofan_engine.rs:1672`；旧实现 `crates/aether-assembly/src/kinematics.rs:79,123`。
- 新能力无产品消费者：`grep "dof_solver|constraint_solver|mechanism::" crates --exclude-dir=aether-assembly` = 0 命中。
- register 未改：`docs/evidence/plan_audit/register.json:799-813`（`status_now:"open"` / `coverage:"none"` / `fixed_evidence:""`）。
- 判定：**crate 层能力成立，产品层 M16 未修**；按 E36 口径应记 partial/not_covered，或另立 app/MCP 接线 WP。若 Lead 明确采用“crate 层即 fixed”口径，也需改 REPORT 的措辞与 M16 残余说明，不能同时写 fixed=1 又写“旧路径未移除”。

### P2（不阻塞三条判据；合并前应修或显式披露，否则会污染“7 种 mate 求解/装配树”能力声明）

**P2-1 平面/轴类 mate 的方向二义与 legacy 语义不一致，且无收敛级测试**
- 新实现：`dof_solver.rs:177-207`（ParallelAxes）、`:208-262`（CoincidentPlanes）、`:263-288`（PlaneMateDistance 复用 CoincidentPlanes 行）、`:289-358`（ConcentricAxes）均只用 `a × b` 对齐块，零残差集合同时包含平行与反平行。
- legacy：`mates.rs:506-537`（CoincidentPlanes 用 `|na+nb|` 逼到反平行）、`:421-451`（ConcentricAxes 把 `ab` 转到 `aa`）、`:486-505`（ParallelAxes 同向）；legacy 测试 `mates.rs:1144-1148` 断言 `dot=-1`。
- 实测（③独立探针）：同一夹具新求解器 `dot=+1` 且残差 7.7e-13 判收敛；legacy 会报角度残差 100 mm。
- 代码文档 `dof_solver.rs:117-119` 声称“Formulations mirror mates.rs so the measured residual … same physical meaning”，对本组 mate **不成立**。
- 现有测试只校验这些 mate 的解析 Jacobian（`dof_solver.rs:1008-1044`），没有任何“收敛到正确位姿/与 legacy 残差一致”的用例 → 该语义分叉不会被门禁发现。

**P2-2 `AngleBetweenPlanes` 0°/180° 奇异回退把两种目标混为一谈（可假满足）**
- `dof_solver.rs:359-415`：`sine <= 1e-9` 时退化为 3 行叉积（`:390-412`），只要求两法向平行或反平行，**不再区分目标 0° 与 180°**。
- 实测（③探针）：目标 0°、初始反平行 → 初始残差 6.1e-15，`solve_ok=true`，最终夹角 π。
- REPORT §5.4（`REPORT.md:73`）只披露“0°/180° 奇异时退化为 2 约束叉积、如实报 rank=2”，**没有披露 0°/180° 被判为同一关系**；若用户请求 0°（平行）会得到 180°（反平行）的“收敛”结果。

**P2-3 装配树嵌套叶子的位姿写回 world/local 混用（静默错位）**
- `tree.rs:343-359`：`apply_assembly_poses` 把 `AssemblyGraph` 的**世界**位姿直接写入叶子的 `local_transform`；`tree.rs:299-307` 的世界变换会再乘父链，因此非 root 级叶子写回后 world ≠ 求解位姿（实测 (10,0,0) → world (10,0,100)）。
- `from_assembly_build`（`tree.rs:323-335`）只产生 root 级叶子，`wp_i3_tree.rs:190-223` 也只测 root 级，所以缺陷未被测试覆盖；REPORT `:29` 的“把求解后的 AssemblyGraph 位姿写回叶子”对嵌套树不成立。
- 建议：写回时用父链逆变换求 local，或对非 root 叶子显式 `Err`（与模块“不静默跳过”的诚实条目一致）。

**P2-4 收敛判据只有相对残差，绝对残差随 bbox 放大（API 级 caveat）**
- `constraint_solver.rs:88-94,212-215,274-355` 的 Ok 判据是 `max|r| / characteristic_length <= 1e-6`；`dof_solver.rs:468-478` 把 characteristic length 取为最大件 bbox 对角线（本 fixture 173.2 mm）。按此，500 mm 件允许 5e-4 mm 残差仍报 converged；测试额外断言绝对 1e-6（`wp_i3_dof_solver.rs:130-134`）与 Gate-S 草案的 `mate_residual_max_mm` 能兜住本波证据，但**库 API 本身**没有绝对残差开关。
- 建议：`SolveOptions` 增加 absolute tolerance（或在 assembly API 层固定绝对界），不要只靠调用方补断言。

### P3（不阻塞；建议顺手修/披露）

- **P3-1 proven-red 是编译级红，不是行为红**：`proven_red.json:52-55` 的 red_phase=compile，`proven_red_dof_solver.log` 只证明“基线没有模块 → E0432”，不能证明测试能识别错误实现。本审查用 ③-M1/M2a/M2b/M3 补了行为级破坏证据；建议作者补一条行为 red（例如在旧 `solve_mates` 语义上跑同样的 DOF 断言）。
- **P3-2 DOF 用例有一条恒真断言**：`tests/wp_i3_dof_solver.rs:205-209` 断言 `remaining_dof == total_dof - grounded_dof - independent_constraints`，而实现（`dof_solver.rs:750`）就是按该式定义的；真正承重的是 `:210` 的硬编码 6、`:212-221` 的 `free_motion_dof` 交叉校验。不影响通过，但别把它当独立验证。
- **P3-3 not_covered 计数口径**：`not_covered=1` 指 M01 产品入口（`REPORT.md:70`），成立；但 `REPORT.md:75` 把“性能未做大装配基准”也写成“属 not_covered”，未进计数，建议要么计入、要么改成“风险/未测”。
- **P3-4 分支落后 master**：HEAD `08e03d2` 的 merge-base 是 `7da123e`，master 现为 `79b76c8`（`bb7d902`/`79b76c8` 改 `crates/aether-kernel/src/persistent_id.rs` 与 WP-I1 证据）。合并门必须在再 merge 后重跑 workspace tests / OCCT 套件 / Gate-S fast，不能把本报告的 89 passed 直接当合并后门禁。
- **P3-5 机构/装配的 characteristic length 取自 bbox/pose，不是固定尺度**（同 P2-4 的第二现场：`mechanism.rs:478-509` 还包含初始 pose 的 |x,y|），大坐标机构的相对残差会被放大。

---

## ⑤ 未验证 / 无法验证之处（不猜）

1. **OCCT feature 套件未跑**：任务书只要求 `-p aether-assembly`；`crates/aether-assembly` 本身与 host feature 无关，但 Lead 的 OCCT 门（`-p aether-app -p aether-kernel -p aether-kernel-occt --features occt`）未由我执行。
2. **workspace 全量套件/clippy 未重跑**：只跑了 `aether-assembly` 套件 + 该 crate 的 clippy；作者 workspace clippy=0 只有日志（3 行），未独立复核。
3. **大装配性能未测**：3–10 件量级瞬时；数十件/成百约束的稠密 SVD 没有基准（REPORT §5.6 已披露）。
4. **初值/分支敏感性没有系统测试**：机构扫角依赖上一角度解做延拓（REPORT §5.3 披露），没有随机初值、远初值、跳变角度、不同分支的测试；病态输入只测了冲突/全接地/不可达驱动角，**NaN/inf 残差路径**（`constraint_solver.rs:218-231`）无测试；退化零长轴/零距点对的 fallback 无测试。
5. **7 种 mate 的收敛正确性无测试**：除 CoincidentPoints 外的 mate 只有解析 Jacobian vs 中心差分（导数正确 ≠ 零残差解正确）；P2-1/P2-2 的行为证据来自我在仓库外的一次性探针，不在仓库测试里。
6. **Gate-S 未 instrument**：5 条草案全部 pending，无法在 Gate-S 语料里运行；不能给出 pass/refused/lie/unknown 数字。
7. **MCP/CLI/DSL 产品行为未实测**：我只核对了 `aether-mcp`/`aether-app`/`aether-lang` 的 diff 为 0 与调用点文本，没有实际调用 `aether_simulate_mechanism_motion` 复跑 E36；按代码未变推断行为不变，但严格说**未跑**。
8. **register.json 未更新**（按流程由 Lead/计划层维护）；M16 最终状态未由我判断。

---

## ⑥ 给 Lead 的合并条件（本报告结论）

1. **M16 记账（P1-1）**：Lead 必须在两种口径中选一个并落到 REPORT：①接受“crate 层 fixed”，则 `fixed/resolved` 措辞要改成明确的能力层口径，并写清产品入口仍未切换；②按 E36 产品证据，M16 应记 `partial/not_covered`，另立 `aether-mcp`+`aether-app` 接线 WP。**在裁定前，不能按 fixed=1 合并记账。**
2. **合并门前重 merge master `79b76c8` 并重跑门禁**（assembly workspace tests、OCCT 套件、Gate-S fast）；本报告的 89 passed 只对 `7da123e` 合并树负责。
3. **P2-1/P2-2 至少修或显式不支持**：平面类 mate 的方向语义必须与 legacy `mates.rs` 对齐（或明确声明允许双向并改 docs/REPORT/Gate-S）；`AngleBetweenPlanes` 0°/180° 奇点不能静默判满足（应显式 `Err`/unsupported 或补离散方向约束）。
4. **P2-3 树嵌套写回必须修**（或对非 root 叶显式 `Err` 并文档化）；**P2-4 建议加绝对残差字段/断言**；P3-1 建议补行为级 proven-red。
5. 以上 1 为记账阻塞，2/3/4 为合并前条件；三条完成判据本身（求解器真收敛、DOF 真秩/冲突、机构真求解）**本审查判定为真**。
