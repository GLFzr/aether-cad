# WP-18.4 独立审查报告（`REVIEW.md`）

- 审查者：独立无记忆审查代理（未参与实现，只认代码 / `git diff` / 现场命令实测）
- 工作树：`G:/newcad/.worktrees/wp-18-4`，分支 `task/wp-18-4`
- 基线：`master @ 36b5091`；被审 HEAD：**`99a71d8`**（其下 `4904d22` 为测试先行）
- 环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-4`、`OCCT_ROOT=…/occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`RUST_TEST_THREADS=1`、`cargo -j 1`（clippy `-j 2`）、`debug`
- 判定口径：功能判据**全部亲手实测**；临时探针用完已 `git checkout -- .` 还原，收尾 `git status --short` 为空

## 0. 结论

**有条件可信**：代码层面**未发现阻塞缺陷**（0 条阻塞项），全部功能判据由审查方独立复现；条件为 3 条**文档/测试覆盖**层面的订正（§7），其中第 1 条是 `REPORT.md` §2 第 12 行与现场不符，第 2 条是缺陷归因措辞，第 3 条是 504 分支缺少确定性用例。三条都不涉及几何正确性、不涉及写域、不涉及既有断言。

| 维度 | 结论 |
|---|---|
| 写域 | 13 个文件，100 % 落在白名单内；`aether-contracts/**` / `Cargo.toml` / `Cargo.lock` / `crates/aether-kernel-occt/build.rs` / `apps/workbench-ui/**` **零改动** |
| 既有断言 | **零变更**（`tests/analytic_shell.rs` diff = 0 行；新用例只在 2 个新文件里） |
| 快路径正确性 | 快/慢路径逐位一致：体积 `rel ≤ 1.1e-15`、面积 `≤ 2.9e-14`、质心 `≤ 5.8e-15` |
| 边界反例 | 4 个新准入条件**逐个守住**（探针实测准入计数器 5 个反例全部 = 0 次准入） |
| 二次抽壳 panic | `from_vec`/`intern_vertex` **真 `Result` 贯穿**；仓库内**无 `catch_unwind`**（仅既有 `cli/mod.rs:691`） |
| 超厚内腔 | `t=5/t=6 → Err`（点名 inner cavity）、`t=2 → Ok 21024.792`；独立解析式 21111.503，rel `4.107e-3` |
| `budget_ms` | **真运行中检查点**：未加预算 48 孔 **538.7 ms**，`budget_ms=1` **9.52 ms** 即被 `boolean_op: request budget exceeded` 掐断（422） |
| 破坏性验证 | 4 组，红→绿**全部复现** |
| 现场复跑 | fmt=0，clippy 4 组=0，kernel **206**、kernel-occt **102**、app **218**、spec_eval **9**，0 failed |
| `disc32` | **0.217 / 0.221 / 0.223 s**（另还原后复跑 0.222 s），均 `< 1.5 s` |

## 1. 写域与红线（§2）

```
$ git diff --name-only 36b5091..HEAD
crates/aether-app/src/server.rs
crates/aether-kernel-occt/src/features.rs
crates/aether-kernel/src/auto_kernel.rs
crates/aether-kernel/src/brep.rs
crates/aether-kernel/src/exact_boolean.rs
crates/aether-kernel/src/healing.rs
crates/aether-kernel/tests/wp_18_4_disc32_performance.rs
crates/aether-kernel/tests/wp_18_4_shell_hardening.rs
docs/evidence/waves/WP-18.4/REPORT.md
docs/evidence/waves/WP-18.4/proven_red.json
docs/evidence/waves/WP-18.4/raw/probe_baseline_behaviour.log
docs/evidence/waves/WP-18.4/raw/proven_red_disc32.log
docs/evidence/waves/WP-18.4/raw/proven_red_shell.log
```

- 白名单外**无文件**；`git diff --name-only … | grep -E "^(Cargo\.toml|Cargo\.lock|crates/aether-contracts/|crates/aether-kernel-occt/build\.rs|apps/workbench-ui/)"` → 空。
- `grep -rn "#\[ignore\]" crates/aether-kernel/src crates/aether-kernel/tests crates/aether-app/src` → **空**。
- `git diff 36b5091..HEAD | grep -E "^\-.*(assert|EPS|tol|1e-)"` → **3 行**，逐条核对后**均非既有断言**：
  - `exact_boolean.rs`（旧 1214 行）`if face.same_sense || … norm() > 1e-9` —— 被替换的**准入判定**本身；
  - `healing.rs`（旧 1263/1265 行）`(pr - radius).abs() < 1e-3`、`…norm() < 1e-2` —— 位于**被整函数删除**的 `apply_holed_shell`（假包围盒）内部。
  即：**没有任何保留路径上的断言、EPS/容差常量被放宽**。
- 实现方声称的“`analytic_shell` 管件用例中途转红、修根因后原样回绿”：
  `git diff 36b5091..HEAD -- crates/aether-kernel/tests/analytic_shell.rs | wc -l` → **0**，该文件一字未改；
  `git diff … -- crates/aether-kernel/tests/ | grep -c "^-[^-]"` → **0**（tests 目录无任何删除行）。**属实**。

## 2. 快路径正确性（§3，本包最大风险）

### 2.1 方法

临时在 `exact_boolean.rs` 加审查钩子（`review_set_force_bsp` 关闭白名单 → 强制走 BSP；`review_reset_admission_log` / `review_admission_log` 记录「准入判定被调用次数 / 放行次数」），配 `crates/aether-kernel/tests/zz_review_probe.rs` 在同一夹具上分别跑两条路径，比对 `solid_metrics` 的体积 / 表面积 / 质心。**探针与钩子均已在提交前删除/还原**（`git status --short` 为空）。

命令：`cargo test -j 1 -p aether-kernel --test zz_review_probe -- --nocapture --test-threads=1`

### 2.2 交叉验证（同一夹具，快路径 vs 强制 BSP）

| 夹具 | 体积 rel | 面积 rel | 质心 rel | 准入 |
|---|---|---|---|---|
| `disc8`：⌀120×12 盘 + 8×⌀6 孔（bolt R40） | **1.094e-15** | 1.281e-16 | 1.825e-15 | 8 次调用 / **8 次放行** |
| `disc12`：同盘 + 12×⌀8 孔（bolt R38） | **5.663e-16** | 2.914e-14 | 5.780e-15 | 12 / **12** |

绝对量级示例（`disc8`）：快路径 `133002.466582 mm³ / 28402.973186 mm² / (0,0,6)`，BSP 同值。**快路径就是慢路径，无几何漂移**。

### 2.3 边界反例（新准入四条件逐个构造）

| 反例 | 违反的条件 | 准入计数 | 体积 vs 独立解析式 | 结论 |
|---|---|---|---|---|
| 孔与外缘**相切**：R60 盘，r20 孔心偏置 40（40+20=60） | `\|offset\|+r < R−1e-6` | 1 次调用 / **0 放行** | 120637.157899 vs 120637.157898，rel **6.682e-12** | 退回 BSP |
| 孔**切穿外缘**：r25 偏置 40（65>60） | 同上 | **0 放行** | 113685.270766 vs 数值积分 113685.302617，rel **2.802e-7** | 退回 BSP |
| **外缘不平行**：轴向 X 的 ⌀120×12 盘 + 轴向 Z 的 ⌀6 孔 | 外缘 ∥ 刀轴 | **0 放行** | 134868.572619 vs 135377.510628，rel 3.759e-3（BSP 自身离散误差；trim 未参与） | 退回 BSP |
| **阶梯刀**（r3 通孔 + r6 沉孔，均严格在盘内） | 工具圆柱**同半径** | **0 放行** | 135038.218622 vs 134925.121286，rel 8.382e-4 | 退回 BSP |
| **阶梯盘**（R60 盘 + R30 凸台 = 2 个外向圆柱） | **至多 1 个**外向圆柱 | **0 放行** | 163651.844511 vs 解析 163651.844511，rel **7.114e-16** | 退回 BSP |

四个条件**全部守住了**，没有出现“该退不退、被错误接纳”。代码侧同样可核：`exact_boolean.rs:1287-1316`（外缘平行 / `outer_cylinders > 1` 拒绝 / `perpendicular.norm() + tool_radius >= radius - 1e-6` 拒绝）、`:1258-1278`（工具圆柱同轴同半径）；`subtract_cylinder_from_exact_brep` 仍由 `point_and_disk_inside_plane_outer_loop`（`:1437`，含 `hole_free_of_existing_inner_loops`）逐个切盘把关。

### 2.4 是否削弱了校验

没有。被删的 `face.same_sense ||`（旧 1214 行）位于**准入谓词**内，只决定“走不走 trim”；trim 内部对 `same_sense` 的使用（`cut.face_same_sense` → 内环朝向，`:1556`）未改；`validate_closed_manifold` 仍由 n-ary 折返路径（`tessellator.rs:484`）与 `try_direct_analytic_exact_boolean`（`:1090`）执行。

## 3. 三条缺陷的根因（§4）

### 3.1 二次抽壳 panic

- `brep.rs:700-724` `QuantizedVertex::from_vec -> Result<Self, String>`（`!is_finite` 与 `|c| > 1e12 mm` 两重拒绝）；`brep.rs:727-757` `intern_vertex -> Result<usize, String>` 并 `?` 传播；`brep.rs:766` `try_build_brep_solid_from_polys -> Result<BRepSolid, String>`，`boolean_brep_fast` / `apply_shell_*` / `extrude_polygon_brep` 全部 `?`。**真 `Result` 贯穿，不是外层兜**。
- `grep -rn "catch_unwind" crates/aether-kernel/src crates/aether-app/src crates/aether-kernel-occt/src` → 仅 `crates/aether-app/src/cli/mod.rs:691`（既有 CLI 顶层，非本 WP 引入）。**判定可信**。

### 3.2 超厚内腔 / 假包围盒

- `apply_shell_legacy` 的 `has_cavities` 分支改为显式 `Err`（`healing.rs:1192-1201`），`apply_holed_shell` **整函数删除**，`grep -rn "apply_holed_shell"` 只剩注释两处。
- 新增 `ensure_shell_removed_material`（`healing.rs:1142`，2 处调用），把“壳的壳返回原体”改判 `Err`，错误串**带两侧体积**。
- 实测（`--nocapture`）：
  - `t=5` → `Err: … could not be certified … carries inner cavity faces …`（点名 inner cavity）；
  - `t=6` → 同型 `Err`；
  - `t=2` → **`Ok`，21024.792 mm³**。
- 独立解析式（外盒/内腔体积差，不引用实现方数字）：
  `π(20²−10²)·50 − π(18²−12²)·46 = 47123.890 − 26012.387 = 21111.503 mm³`；
  实测 21024.792 → `rel = 4.107e-3`，在用例声明的 2 % 容差内，且方向（偏小）与内接多边形网格一致。

### 3.3 `budget_ms` 是不是真控制

- **运行中检查点**（不是事后计量）：`brep.rs:2519`（`boolean_brep_fast`）、`exact_boolean.rs:1111`（`boolean_exact_brep`，n-ary 折返逐孔经过）、`healing.rs:720`（`apply_shell`）、`auto_kernel.rs` 各 feature 的 `deadline.or_else(request_deadline)`、`aether-kernel-occt/src/features.rs` 5 处。`server.rs:91` 在调用 `handle_jsonrpc_request` **之前**进入 `RequestDeadlineGuard`（thread-local + `Drop` 清理）。
- 亲自实测（`crates/aether-app/src/server.rs` 临时探针，已还原）：

| 场景 | 实测 |
|---|---|
| 48 孔 `linear_pattern`，**不带** `budget_ms` | `200`，wall = **538.742 / 536.490 / 539.471 / 542.987 / 542.379 ms**（5 次） |
| 同一程序，`budget_ms=1` | **`422`**，`elapsed_ms=9.5247`，`budget_exceeded=true`，错误串 `Evaluation failed: boolean_op: request budget exceeded: the request's wall-clock deadline passed before the boolean operation` |
| 宽松预算 | `200`，`elapsed_ms=1.896`，`budget_exceeded=false` |
| 预算已花光 + `TWO_STEP_SOURCE`（含 `drill_hole`） | **`422`**（3/3 次），`elapsed 0.42~0.45 ms`，错误串同上 |
| 预算已花光 + **纯 box**（无布尔检查点） | **`504`**，`budget_exceeded=true`、`has_error=true`、**`has_snapshots=true`**、`has_parameters=true`、`elapsed_ms=0.1326` |
| `422` 响应体 | `stale_state_cleared=true`、`budget_ms/elapsed_ms/budget_exceeded`、`evaluation`（无 `snapshots`） |

结论：`budget_ms` 是**真检查点**（538.7 ms → 9.5 ms 的中途掐断只可能来自运行中检查点）；三态**语义正确**：504 明确携带 `error` + `budget_exceeded` + 部分结果（`snapshots`/`parameters`），不会冒充 200 的完整成功。

## 4. 破坏性验证（§5，4 组，全部亲手做）

每组：改坏 → 跑对应用例取退出码与失败摘要 → `git checkout --` 还原 → 复跑确认回绿。

| # | 还原/改坏的内容 | 退出码 | 失败摘要 | 还原后 |
|---|---|---|---|---|
| R1 | 白名单准入退回基线（`if face.same_sense { return false; }`，即 `master` 的“外向圆柱一律拒”） | **101** | `disc32: 5.372 s` → `the 32-hole disc must rebuild in <= 1.5 s … measured 5.372 s` | 0.222 s 绿 |
| R2a | 仅去掉 `from_vec` 的非有限/超大坐标检查 | **0** | 仍绿 —— 上游 `build_analytic_inner_polys` 有限性检查先拦下 | — |
| R2b | 再去掉 `build_analytic_inner_polys` 的有限性检查 | **0** | 仍绿 —— 说明符号修复后该夹具**已不产生 NaN 顶点** | — |
| R2c | 在 R2b 基础上还原 `shell_signed_distance` 的双重取负 | **101** | `brep.rs:740:42: attempt to add with overflow`（与基线 `brep.rs:600` 同源，行号随文件增长而移动）+ `must return Err, not panic` | 绿 |
| R2d | 只还原符号 bug（保留守卫） | **101** | 重抽壳用例**绿**（`Err: vertex x coordinate -92233720368547760000 mm exceeds the 1e12 mm …`，守卫真把 NaN 变成可归因 `Err`）；超厚用例在 **`t=2` 对照**上红（符号 bug 破坏可行壳） | 绿 |
| R3 | `healing.rs` 整文件退回 `36b5091` | **101** | 两用例全红：`t=2` 壳体积 13724.899（rel 3.499e-1）；重抽壳 `t=5` **`Ok` 148000.000 mm³** | 绿 |
| R4 | `ensure_shell_removed_material` 改回无条件 `Ok` | **101** | 重抽壳用例红（`t=5 returned Ok with volume 148000.000`）；**超厚内腔用例仍绿** | 绿 |

还原后复跑：`wp_18_4_shell_hardening` → `2 passed`（exit 0）；`wp_18_4_disc32_performance` → `0.222 s`（exit 0）；`cargo fmt --all -- --check` → exit 0；`git status --short` → 空。

**归因更正（对应 §7 条件 2）**：审查任务书给出的映射「`ensure_shell_removed_material` 改回 `Ok` → 超厚内腔用例变红」与实测不符 —— R4 证明它只钉住**重抽壳 no-op**；超厚内腔用例由 `has_cavities → Err` + 删除 `apply_holed_shell` 钉住（R3）。同理，`from_vec` 守卫单独撤销（R2a/R2b）**不会**让 panic 用例变红，因为该夹具的真实触发链是「符号 bug → 发散 → NaN」，符号修好后 NaN 不再出现。

## 5. 现场复跑（§6）

```
cargo fmt --all -- --check                                            # exit 0
cargo clippy -j 2 -p aether-kernel --all-targets -- -D warnings        # exit 0
cargo clippy -j 2 -p aether-kernel --no-default-features --all-targets -- -D warnings  # exit 0
cargo clippy -j 2 -p aether-app --all-targets -- -D warnings           # exit 0
cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings   # exit 0（额外一组）
```

| 套件 | 审查方计数 | 实现方声称 | 一致 |
|---|---|---|---|
| `aether-kernel` | **206 passed / 0 failed**（39 个 binary） | 206 | ✅ |
| `aether-kernel-occt` | **102 passed / 0 failed**（19 个 binary） | 102 | ✅ |
| `aether-app`（全量） | **218 passed / 0 failed**（34 个 binary） | 218 | ✅ |
| `spec_parameterization_eval` | **9 passed / 0 failed** | 9 | ✅ |

`spec` 的“82 件 CATIA 基线”：fixture `crates/aether-app/tests/fixtures/spec_baseline_volumes.json` **未被本 WP 触碰**（不在 diff 内），实点 **82** 个零件体积（chassis 33 + porsche911 23 + turbofan 26），容差 `SPEC_DRIFT_REL_TOL = 1e-7` 且 `drift_tolerance()` 已无逐件豁免。

`disc32`（多跑，含还原后）：

| 次数 | 实测 | 判据 |
|---|---|---|
| 1 | **0.217 s** | < 1.5 s |
| 2 | **0.221 s** | < 1.5 s |
| 3 | **0.223 s** | < 1.5 s |
| 还原后 | **0.222 s** | < 1.5 s |

体积 `124859.458 mm³` vs 闭式解 `π(R²−32r²)h`，rel `1.748e-15`（4 次完全一致）。**无一次抖动到 >1.5 s**。

## 6. `REPORT.md` 诚实性（§7）

逐条比对 `docs/evidence/waves/WP-18.4/REPORT.md` §2 的 14 行：

| 行 | 结果 |
|---|---|
| 1 `disc32` 0.224 s | 亲测 0.217/0.221/0.223 ✅（量级一致，非“恰好同值”） |
| 2 二次抽壳 `Err` | ✅（`Err` 文案与两侧体积逐字一致） |
| 3 超厚内腔 `t=5/6 Err`、`t=2 Ok 21024.792`、闭式解 21111.503 | ✅ 全部逐字复核 |
| 4 / 5 / 6 / 14 套件计数 9 / 206 / 102 / 218 | ✅ 全部一致 |
| 7~10 fmt / clippy ×3 | ✅ exit 0（另加 occt clippy） |
| 11 OCCT 批量切 == 逐次 == 闭式解 | 未独立重跑（`aether-kernel-occt` 102 passed 含 4 条批量切单测，均绿） |
| **12 预算三态** | **⚠️ 第 12 行“预算已花光 → 504（elapsed 0.09 ms）”在审查机上不可复现**：同一用例 3/3 次得 **422**（`elapsed 0.42~0.45 ms`，错误串 `boolean_op: request budget exceeded`）。504 分支本身**真实可用**（纯 box + 1 ns 预算 → 504，带 `snapshots`/`parameters`/`error`/`budget_exceeded`），只是该用例选用的 `TWO_STEP_SOURCE` 含 `drill_hole`，必然先撞布尔检查点 → 422。属**记录与实际执行路径不符**，非伪造 |
| 13 S09 顶层降级 | ✅（`degraded:false,warning_count:0` 与带 warning 的 `requested_value_mm=20.0` 均复现） |

`fixed=6 / resolved=2 / not_covered=3`：

- **not_covered 未被混进 fixed**：3 条均可核 ——
  ① `R03` 源码体积上限：`grep -rn "MAX_SOURCE\|source_code.len()\|MAX_CODE" crates/aether-app/src` 无命中，确实未做；
  ② OCCT 只有单遍：`features.rs` 文档明写 `one batched pass, not multiple threads`，且 `grep SetRunParallel` 无命中；
  ③ 阶梯盘 / 偏心切外缘仍走 BSP：本次审查用探针**实测**为“0 准入 → 退 BSP”，属实。
- **resolved=2** 与代码一一对应（删除假包围盒 / 无材料壳 `Err`）。
- **fixed=6 的计数口径需 Lead 留意**：其中 ③「`shell_signed_distance` 平面符号反转」是**本 WP 途中发现的潜伏缺陷**，不在 WP-18.4 登记的三条缺陷里；把它计入 fixed 属于“交付工作量”口径而非“登记缺陷”口径（REPORT 已逐条列名，不算混账，但与 §2 表头“修复登记缺陷”读法不同）。

## 7. 问题清单（含是否阻塞）

| # | 位置 | 问题 | 阻塞 |
|---|---|---|---|
| P1 | `docs/evidence/waves/WP-18.4/REPORT.md:105` | §2 第 12 行“预算已花光 → **504**（elapsed 0.09 ms）”与本机 3/3 次的 **422**（`boolean_op: request budget exceeded`，elapsed 0.42~0.45 ms）不符；504 需“请求完成但越过截止点”才出现（已用纯 box 复现并验证其部分结果标注） | 否（文档订正） |
| P2 | `crates/aether-app/src/server.rs:1348-1365` | 三态里 **504 分支没有被确定性钉住**：`match tight_status { 504 => … }` 只是条件校验，用例选源必然先撞检查点 → 实跑只覆盖 200 与 422。建议补一条“无布尔检查点的程序 + 1 ns 预算”的 504 断言（本审查已现场证明该分支可用） | 否（测试覆盖） |
| P3 | `docs/evidence/waves/WP-18.4/REPORT.md:51-58`（动作 (c)-1）/ `crates/aether-kernel/src/brep.rs:695` | “`QuantizedVertex::from_vec` 守卫（**根除**二次抽壳 panic）”归因过强：R2a/R2b 证明单撤该守卫用例仍绿；真正让该夹具转成 `Err` 的是 `build_analytic_inner_polys` 有限性检查（`healing.rs:1118-1125`）+ `ensure_shell_removed_material`（`healing.rs:1142`）。符号修复（`healing.rs:861`）才是发散的真根因。守卫本身正确且有牙（R2d 证明），只是**当前无用例覆盖它** | 否（措辞 + 可补一条针对性用例） |

未发现：写域越界、契约/Cargo/前端改动、既有断言变更、静默放宽容差、`#[ignore]`、`catch_unwind` 兜底、假几何放行、`not_covered` 计入 `fixed`。

## 8. 审查用临时探针（已全部清理）

- `exact_boolean.rs` 临时钩子 `review_set_force_bsp` / `review_admission_log` / `review_reset_admission_log`（用于强制 BSP 与统计准入次数）——已 `git checkout --` 还原；
- `crates/aether-kernel/tests/zz_review_probe.rs`（7 条夹具对比 / 反例）——已删除；
- `crates/aether-app/src/server.rs` 临时用例 `zz_review_unbudgeted_timing_and_504_shape`（无预算耗时 + 504 载荷形状）——已 `git checkout --` 还原。
