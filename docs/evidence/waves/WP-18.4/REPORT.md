# WP-18.4 报告（`disc32` 性能、抽壳缺陷根治与 `R02/R03`/`S09` 接线）

- 分支：`task/wp-18-4`（工作树 `G:/newcad/.worktrees/wp-18-4`）
- 基线：`master @ 36b5091`（proven-red 提交 `4904d22`，测试先行；实现提交见文末）
- 环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-4`、`OCCT_ROOT=…/occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`cargo -j 1`、`RUST_TEST_THREADS=1`、`debug`
- 口径：**fixed = 6 / resolved = 2 / not_covered = 3**（逐条见 §2 末与 §5）

## 1. 做了什么（逐条对应 WP-18.4 动作编号）

### 动作 (b)-1 · `disc32`：O(1) direct-trim 白名单纳入「实心圆盘 + 严格在内孔」

`crates/aether-kernel/src/exact_boolean.rs` 的 `is_cylinder_inside_box_faces`（direct analytic
cylinder trim 的准入判定）原先只接受 `Plane` 面与**内向**（`same_sense == false`，即已钻孔壁）
圆柱面。实心圆盘的外缘是**外向**圆柱面，因此 `disc32` 的 32 个孔全部被拒，逐孔回退 BSP
（`WP-K11` §5.2 记录 6.62 s / master 21.52 s）。

放开条件（严格写入判定与文档注释）：

1. 外缘圆柱与刀轴**平行**；
2. 全盘**至多 1 个**外向圆柱（阶梯盘有两个 → 仍走 BSP）；
3. 刀具体在横截面内**严格位于外缘之内**：`|刀轴横向偏移| + 刀半径 < 外缘半径 − 1e-6`，即孔严格落在环带材料内、永不切到外缘；

并额外收紧：工具的**所有**圆柱面必须同轴同半径（trim 只按“第一个圆柱面”的半径下刀，阶梯刀会被
错表达 → 保持 BSP）。

配合 trim 自身的 `point_and_disk_inside_plane_outer_loop`（切盘必须严格落在两个平面帽外环内、
且与所有既有内环不相交），孔的全部边界就是两个帽圆 + 新孔壁——正是解析 trim 写出的拓扑。
`WP-K11` §5.2 的“无关曲面材料”反例（转向节轴颈/弹簧座孔）与转向节基线仍被拒（非同心/多向轴），
`spec_parameterization_eval` 82 件 CATIA 体积逐字不变。

实测：**5.490 s → 0.224 s**（三次 0.224/0.224/0.228 s），体积 124 859.458 mm³ 与闭式解
`π(R²−32r²)h` 相对误差 **1.7e-15**。

### 动作 (b)-2 · OCCT `boolean_subtract_many`：单遍批量切割 + 路由接通

- `crates/aether-kernel-occt/src/features.rs` 新增 `pub fn boolean_subtract_many(kernel, base, tools, deadline)`：
  把 `base − t0 − … − tn` 编成**一条** DIMACS 子句 `[+1, −2, …]`，交给
  `Solid::boolean(...).build_vec()`——`BOPAlgo_CellsBuilder` 一次 `Perform()` 解决全部相交、
  一次 `RemoveInternalBoundaries()`、一次 history relay。返回前做四项独立实测复核：单实体、
  不得增材、包围盒不得变大、输入水密则输出必须水密（沿用 `FEATURE_VOLUME_*`/`FEATURE_BBOX_*` 容差）。
- `crates/aether-kernel/src/auto_kernel.rs` 的 `boolean_subtract_many` 新增 OCCT-owned 分支
  （base + 全部 tool 均 OCCT-owned 时走批量；失败则退回历史逐次 `boolean_op`，因此只能更快或等价）。
  这就是 `WP-K11` §5.3 里列为 not_covered 的“OCCT 侧 BOPAlgo 批量未实现”。

**并行口径（诚实声明）**：cadrum 的 FFI 面没有 `BOPAlgo_Options::SetRunParallel`，且本仓库明确禁止
跨 Rust 线程并发调用 OCCT（handover 硬边界 #5，`0xc0000005`）。所以“并行批量切割”落地为
**单遍批量**（一次 BOPAlgo 遍历全部 operand，取代 N 次），**不是**多线程。见 §5 not_covered-2。

实测：48 孔板 OCCT 批量切 155 287.611020 mm³ == 逐次三次切 155 287.611020 mm³ == 闭式解（相对误差 0）。

### 动作 (c)-1 · `brep.rs` `QuantizedVertex` 守卫（**纵深防御**，非 panic 的唯一根因）

> **归因订正（独立审查 R2a/R2b/R2c/R2d，2026-12-13）**：本报告初版把这条写成“根除二次抽壳 panic”，
> 归因**过强**。审查的破坏性实验给出的真实链条是：
> **真根因 = `shell_signed_distance` 平面符号双重取负（`healing.rs`，动作 (c)-2 末条）→ 定点迭代
> 每轮翻倍发散 → 偏移顶点成 `−2^64` / NaN**；把这个符号 bug 还原（R2c）复现 panic，而**单独撤销
> `from_vec` 守卫（R2a/R2b）那条用例仍然是绿的**——因为符号修好后该夹具不再产生非线性顶点。
> 守卫有牙（R2d：守卫在 + 符号坏 → `Err: vertex x coordinate -92233720368547760000 mm exceeds the
> 1e12 mm representable extent…`，把 panic 变成可归因错误），属**纵深防御**，不是唯一根因。
> 三条守护（`from_vec` 判据、`build_analytic_inner_polys` 有限性检查、`ensure_shell_removed_material`）
> **一条未删**，并新增 `a_non_finite_or_out_of_range_polygon_vertex_is_refused_by_name` 直接钉住守卫本身
> （审查指出“当前无用例覆盖它”）。

`QuantizedVertex::from_vec` 由 `Self` 改为 `Result<Self, String>`：`!is_finite()` → `Err`，
`|坐标| > 1e12 mm` → `Err`（量化 ×1e4 后仍远离 `i64` 上界，`intern_vertex` 的 `bucket ± 1`
邻域扫描不再可能溢出）。`intern_vertex` 改为 `Result<usize, String>`；新增
`try_build_brep_solid_from_polys(...) -> Result<BRepSolid, String>` 贯穿布尔、抽壳与棱柱构造；
`boolean_brep_fast`、`apply_shell_with_self_healing`、`apply_shell_legacy` 全部改为 `?` 传播。
实测分层（新用例逐层断言）：有限但荒谬的 `−2^64` 过得了多边形面积过滤 → 被守卫点名拒绝；
NaN 顶点先被 `CsgPoly::area()` 丢弃（`NaN > 1e-9` 为假）→ 结果非水密但**不 panic**；
不可失败入口返回空非水密替身。

无返回 `Result` 的两个构造器（`make_box_brep`/`make_cylinder_brep`/圆锥）继续用
`build_brep_solid_from_polys` 不可失败包装：失败时返回**空、非水密**实体（`is_watertight=false`、
体积 0、名字自带 `[refused: …]`），既有所有水密/体积门都会拒绝它，不会把失败当成功。

### 动作 (c)-2 · `healing.rs`：内腔翻转不可行 → 显式 `Err`，删除假包围盒 `apply_holed_shell`

- `apply_shell_legacy` 的 `has_cavities` 分支不再调用 `apply_holed_shell`，而是返回点名原因的
  `Err`（轴对齐包围盒不是等壁厚壳；附 `WP-K10` REVIEW P2-2 / S05 溯源）。
- `apply_holed_shell` **整函数删除**（约 100 行），杜绝“再用假包围盒”。
- `build_analytic_inner_polys` 增加 `offset_verts` 有限性检查（NaN/Inf → `None`，交回显式拒绝路径）。
- 新增 `ensure_shell_removed_material`：**删不掉材料的壳是静默 no-op，必须 `Err`**（契约 D4.3 同一
  规则）。它正是“二次抽壳”在根因修好后的诚实答案：空心盒再抽壳 t=5，结果与输入同为 148 000 mm³。
- **顺带修掉被动作 (b)-1 暴露的真根因**：`shell_signed_distance` 的 `Plane` 分支把
  `sign * (p−origin)·n` 写成双重取负（`orient` 已返回材料外向法向），当**面存储法向与外向 hint 相反**
  （`same_sense=false` 的帽面）时符号反了，定点迭代每轮把顶点推离目标面并翻倍：管件底帽边缘
  64 轮后发散到 `z = −2^64`（正是 `-18446744073709552000`）。改为 `(p−origin)·n` 后收敛。

### 动作 (d) · `server.rs`：`budget_ms` 实测超时控制 + `S09` 降级诚实透传

1. `POST /api/evaluate` 接受可选 `budget_ms`（有限正数，否则 400）。请求期间进入
   `aether_kernel::brep::RequestDeadlineGuard`（thread-local、`Drop` 清理），内核在
   `boolean_exact_brep` / `boolean_brep_fast` / `apply_shell_with_self_healing` /
   `AutoKernel` 各 feature / OCCT 批量切 处逐点检查：
   - **中途超时（命中几何检查点）→ 422**：内核在检查点拒绝 → 评估 `Err` →
     `stale_state_cleared=true` + `budget_ms/elapsed_ms/budget_exceeded=true`，**无 `snapshots`**
     （中途失败的请求没有可交付的整程序状态）；
   - **完成但超时（该程序不含检查点）→ 504**：几何算完了，但请求没守住预算，因此这不是完整成功：
     `partial=true` + `partial_reason` + 明确 timeout `error` + 结果（`snapshots`/`parameters`/
     `evaluation`，R02 语义）；
   - **未超时 → 200**：`budget_ms/elapsed_ms/budget_exceeded=false`，且不带 `partial`。
   - 三态由**同一用例的四条确定性分支**钉住（200 / 检查点 422 / 无检查点 504 / 48 孔冷启动 422），
     不再依赖“先跑过一遍”的 DAG 缓存状态（见 §2 第 12 行）。
2. `S09`：每个 snapshot 的 `healing_warning` 与 `representation_honesty.degraded` 提升到响应顶层
   `degraded` / `warning_count` / `warnings[]`（逐条含 `step_index`、`feature_name`、
   `requested_value_mm`、`fallback_value_mm`、`reason`、`representation`），**且 `degraded:false` 也
   显式写出**——降级不再只能靠翻 `snapshots` 数组才发现，也不会被包成 `ok`。

## 2. 完成判据自检（判据 / 实测值 / 命令 / 结论）

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `disc32 ≤ 1.5 s` | **0.224 s**（三次 0.224/0.224/0.228；基线 5.490 s，**24.5×**）；体积 124 859.458 mm³ vs 闭式解 rel **1.7e-15**，并且确实比未钻孔盘少 32 孔 | `cargo test -j 1 -p aether-kernel --test wp_18_4_disc32_performance -- --nocapture --test-threads=1` | 通过 |
| 2 | 二次抽壳**不 panic**，必须 `Err` | `re_shell t=5` → `Err: … removes no material … 148000.000000 mm^3 against the input's 148000.000000 mm^3`；`t=2` → `Err` 同型（基线：`brep.rs:600 attempt to add with overflow` panic）。归因：真根因是 `shell_signed_distance` 平面符号双重取负，见 §1 动作 (c)-1 的审查订正 | `cargo test -j 1 -p aether-kernel --test wp_18_4_shell_hardening -- --nocapture --test-threads=1` | 通过 |
| 3 | 局部超厚抽壳**显式报错** | Ø40/Ø20×50 管（10 mm 壁）闭合抽壳 `t=5` / `t=6` → `Err`（点名 inner cavity + 拒绝包围盒）；`t=2` 可行对照 → `Ok 21024.792 mm³` vs 闭式解 21111.503（rel 4.1e-3，40 边形网格误差内） | 同上 | 通过 |
| 4 | `spec_parameterization_eval` 82 件 CATIA 基线零回归 | **9 passed / 0 failed**（82 个零件体积逐字比对所在套件；测试注释 82 parts） | `cargo test -j 1 -p aether-app --test spec_parameterization_eval -- --test-threads=1` | 通过 |
| 5 | `aether-kernel` 套件全绿 | **207 passed / 0 failed**（39 个 test binary；含本 WP 的 4 条集成用例） | `cargo test -j 1 -p aether-kernel` | 通过 |
| 6 | `aether-kernel-occt` 套件全绿（含 4 条新批量切单测） | **102 passed / 0 failed** | `cargo test -j 1 -p aether-kernel-occt` | 通过 |
| 7 | `cargo fmt --all -- --check` | exit 0 | 同名 | 通过 |
| 8 | `cargo clippy -j 2 -p aether-kernel --all-targets -- -D warnings` | exit 0 | 同名 | 通过 |
| 9 | `cargo clippy -j 2 -p aether-kernel --no-default-features --all-targets -- -D warnings` | exit 0 | 同名 | 通过 |
| 10 | `cargo clippy -j 2 -p aether-app --all-targets -- -D warnings` | exit 0 | 同名 | 通过 |
| 11 | OCCT 批量切正确性 | 48 孔板：批量 155 287.611020 == 逐次 155 287.611020 == 闭式解 mm³ | `cargo test -j 1 -p aether-kernel-occt --lib batched_cut -- --nocapture --test-threads=1` | 通过 |
| 12 | `budget_ms` 真的被强制执行（三态**确定性**） | 四条分支各自 fresh backend，实跑：① 宽松预算 → **200**（elapsed 2.30 ms，`budget_exceeded=false`，无 `partial`）；② 预算已花光 + **含布尔检查点**的程序（`drill_hole`）→ **422**（elapsed 0.415 ms，`stale_state_cleared=true`，**无 `snapshots`**，错误串含 `request budget exceeded`）；③ 预算已花光 + **无几何检查点**的程序（纯 `box`）→ **504**（elapsed 0.134 ms，`partial=true` + `partial_reason` + `error`，`snapshots` 1 条且 `volume_after_mm3=400000`）；④ 冷启动 48 孔 + `budget_ms=1` → **422**（elapsed 9.66 ms 被 `boolean_op: request budget exceeded` 掐断；未加检查点前同一请求跑满 **511.27 ms**〔本机〕/ **538.7 ms**〔审查机〕） | `cargo test -j 1 -p aether-app --lib server::tests::test_evaluate_budget -- --nocapture --test-threads=1` | 通过 |
| 13 | `S09` 降级顶层透传 | 干净评估 → `degraded:false, warning_count:0`；带 warning 的步骤 → `warnings[0].healing_warning.requested_value_mm == 20.0`、`reason`、`representation` | `cargo test -j 1 -p aether-app --lib test_evaluate_reports_degradation -- --nocapture --test-threads=1` | 通过 |
| 14 | `aether-app` 全量套件（含 FSEC / Gate 相关 app 级集成测试） | **218 passed / 0 failed**（exit 0，`app_final2.log`） | `cargo test -j 1 -p aether-app --no-fail-fast` | 通过 |
| 15 | 纵深防御守卫**本身**有用例（审查 P3 指出原先无覆盖） | 有限但荒谬的 `−2^64` → `Err` 点名 `exceeds … weld table`；NaN/±inf → 要么被守卫拒、要么先被 `CsgPoly::area()` 丢弃，两者都**不 panic 且不得水密**；不可失败入口 → 空非水密替身 | `cargo test -j 1 -p aether-kernel --test wp_18_4_shell_hardening -- --nocapture --test-threads=1` | 通过 |

**计分口径（不重复计数）**

- **fixed = 6**（口径 = **交付量**，不是“登记缺陷数量”）：① `disc32` direct-trim 白名单；
  ② `QuantizedVertex`/`intern_vertex` 的 `Result` 守卫（**纵深防御**，见 §1 动作 (c)-1 的审查订正）；
  ③ `shell_signed_distance` 平面符号反转（**途中发现的潜伏缺陷**，被 ① 暴露）；
  ④ OCCT 单遍批量切 + 路由；⑤ `R02/R03` 请求级预算端到端（`budget_ms` + 各阶段检查点 + 实测三态）；
  ⑥ `S09` 降级顶层透传。
  按交付量计的依据：③ 没有对应登记项（它是本 WP 途中发现的），若按登记缺陷量计它会被漏掉，
  而它恰是 §3 panic 的真根因；因此这里按“本 WP 实际交付的修复”计数，并在 §5 中注明 ③ 的来源。
  **不为了凑数改数字**：6 条各有独立判据/用例，② 与 ③ 不合并（前者是纵深防御、后者是根因）。
- **resolved = 2**（用显式拒绝消解、不产出假几何）：① 假包围盒 `apply_holed_shell` 删除 → 局部超厚内腔 `Err`；
  ② 二次抽壳静默 no-op（返回未改变的体）→ `Err`。
- **not_covered = 3**：见 §5。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

基线 `36b5091`（`master`，不含本 WP 任何实现）；测试先行提交 **`4904d22`**。
证据：`docs/evidence/waves/WP-18.4/proven_red.json` + `raw/proven_red_disc32.log`、
`raw/proven_red_shell.log`、`raw/probe_baseline_behaviour.log`。

| 用例 | 退出码 | 修复前实测 | 判据 | 输出摘要 |
|---|---|---|---|---|
| `disc32_boolean_subtract_many_rebuilds_within_budget` | 101 | **5.490 s**（体积已正确，rel 1.2e-15） | ≤ 1.5 s | `the 32-hole disc must rebuild in <= 1.5 s … measured 5.490 s: the bores did not take the direct-trim whitelist and fell back to the BSP path` |
| `re_shell_of_a_closed_shell_is_refused_instead_of_panicking` | 101 | **panic** `brep.rs:600 attempt to add with overflow`（t=2/3/5 均触发） | 返回 `Err`、不 panic | `thread … panicked at crates\aether-kernel\src\brep.rs:600:42: attempt to add with overflow` |
| `locally_over_thick_cavity_is_refused_not_swallowed_by_a_bounding_envelope` | 101 | `t=5` → **Ok 38 463.891 mm³**（输入 47 123.890 的 81.6 %）；`t=6` → **Ok 44 203.829 mm³**（更厚的壳反而更多材料） | `t=5/6` 必须 `Err`，`t=2` 仍 `Ok` | `a 5 mm inward shell … must be refused; got Ok with 38463.891 mm^3 out of the 47123.890 mm^3 input` |

修复前行为矩阵（探针，`raw/probe_baseline_behaviour.log`）另记录了 100×80×50 盒 t=2/3/5 的
“一次抽壳 Ok、二次抽壳 panic”与管件 t=1…8 的完整响应，证明本 WP 的修法不是“一刀切拒绝”。

> **关于第二行的“根因”**：`panic` 本身是基线事实（可复现），但**归因**以 §1 动作 (c)-1 的审查订正为准
> ——真根因是 `shell_signed_distance` 的符号双重取负；`from_vec`/`intern_vertex` 守卫是纵深防御
> （审查 R2a/R2b：单撤该守卫用例仍绿；R2c：还原符号 bug 才复现 panic；R2d：守卫在 + 符号坏 → 点名
> 坐标的 `Err`）。本报告初版在此处写成“也未防溢出导致 panic”，已按审查结论改正。

## 4. 影响面

### 改动文件（全部在白名单内）

| 文件 | 改动 |
|---|---|
| `crates/aether-kernel/src/brep.rs` | `QuantizedVertex::from_vec` 守卫 + `intern_vertex` 传播；新增 `try_build_brep_solid_from_polys` 与退化占位体；`boolean_brep_fast`/梭柱构造改 `?`；新增请求预算作用域（`RequestDeadlineGuard`/`request_deadline`/`check_request_deadline`，因写域不允许新增模块文件而落在本文件） |
| `crates/aether-kernel/src/healing.rs` | 删除 `apply_holed_shell`；内腔回退显式 `Err`；`ensure_shell_removed_material`；`build_analytic_inner_polys` 有限性检查；`shell_signed_distance` 平面符号修复；`try_` 传播；入口预算检查 |
| `crates/aether-kernel/src/exact_boolean.rs` | direct-trim 白名单（外缘圆柱 + 严格在内）；工具同轴同半径收紧；`boolean_exact_brep` 预算检查点 |
| `crates/aether-kernel/src/auto_kernel.rs` | OCCT 批量切路由；`*_impl` 统一取 `deadline.or_else(request_deadline)` |
| `crates/aether-kernel-occt/src/features.rs` | 新增 `pub fn boolean_subtract_many` + 4 条单测 |
| `crates/aether-app/src/server.rs` | `budget_ms` 解析/守卫/实测三态（504 分支新增 `partial`/`partial_reason`）；`snapshot_honesty_summary` + 顶层 `degraded`/`warnings`；2 条 lib 测试（预算用例含 4 条确定性分支） |
| `crates/aether-kernel/tests/wp_18_4_disc32_performance.rs` | 新增（proven-red 提交内，本轮只做 `cargo fmt` 重排） |
| `crates/aether-kernel/tests/wp_18_4_shell_hardening.rs` | 新增（3 条：重抽壳 Err、超厚内腔 Err、纵深防御守卫直接覆盖） |
| `docs/evidence/waves/WP-18.4/**` | `proven_red.json` + `raw/*.log` |

### 契约 / 既有断言 / 容差

- **未触碰契约**：`aether-contracts` 无 diff，`T15.0b_contract.md` 无 diff；不新增 trait 成员
  （`boolean_subtract_many` 仍是 inherent 方法，OCCT 侧是 `features.rs` 的自由函数）。
- **未放宽任何容差、未删/跳过任何既有测试**：`git diff` 中不存在对既有断言值的修改；
  `#[ignore]` 计数不变。
- **既有测试有 1 处“行为变严”导致的连锁**：`crates/aether-kernel/tests/analytic_shell.rs`
  的 `analytic_shell_of_hollow_tube_has_constant_wall` 在本 WP 中途一度转红——不是断言被改，
  而是它**抓到了** `shell_signed_distance` 平面符号缺陷（direct-trim 让管件底帽走 `same_sense=false`
  的帽面）。修根因后该测试**原样**回到绿（壁厚中位数仍 1.993835 mm、体积仍 20 023.612 mm³）。
- **公开 API 增加**（仅增不改）：`brep::{try_build_brep_solid_from_polys, RequestDeadlineGuard,
  request_deadline, check_request_deadline, REQUEST_BUDGET_EXCEEDED_PREFIX}`、
  `aether_kernel_occt::features::boolean_subtract_many`。
- **行为变化（诚实记录）**：
  1. `/api/evaluate` 成功响应新增 `degraded`/`warning_count`/`warnings`（恒在），带 `budget_ms` 时新增
     `budget_ms`/`elapsed_ms`/`budget_exceeded`；超时返回 **422**（命中几何检查点，无可交付几何）或
     **504**（无几何检查点、算完但超预算：新增 `partial=true` + `partial_reason`，结果照常随附）。
  2. 带内腔且解析偏移不可证的抽壳从 `Ok(包围盒伪体)` 变为 `Err`。
  3. 删不掉材料的壳（含“壳的壳”）从 `Ok(未改变的体 / panic)` 变为 `Err`。
  4. 实心盘上的孔由 BSP 变为解析 direct trim：**拓扑仍是 MANIFOLD_SOLID_BREP，体积 rel ≤ 1.7e-15**，
     但面片三角化来自精确 B-Rep 的弦差容差（与 `WP-K11` 已生效的交付路径一致）。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

**not_covered = 3**

1. **`R03` 的“源码体积上限”未做**：Gate-S `C-AUDIT-R03-huge-source`（5 MB 注释源码仍被接受）属于
   `WP-18.5` 的动作清单（`crates/aether-app/src/routes/eval.rs` 等），不在本 WP 写域。本 WP 交付的是
   `R03` 的**时间预算**部分（wall-clock）。**请 Lead 在合并时按此口径记账**，避免与 `WP-18.5` 重复或漏账。
2. **OCCT 批量切只有“单遍”，没有“多线程”**：cadrum FFI 未暴露 `BOPAlgo_Options::SetRunParallel`，
   且仓库硬边界禁止跨线程并发 OCCT。若要真并行，需改 `vendor/cadrum`（写域外）或 OCCT 构建开启 TBB。
   当前交付为“1 次 Perform() 取代 N 次”，实测与逐次切结果一致。
3. **direct-trim 白名单的边界**：仅“实心盘（至多 1 个外向圆柱）+ 严格在内孔”；**阶梯盘**（两个外向圆柱）、
   **偏心孔切到外缘**、**多向轴铸件**仍走 BSP（正确但慢）。若后续需要，可把“多段外缘 + 每段严格包含”
   写进白名单，但需要新的 witness。

**风险**

1. `disc32` 判据是 wall-clock（1.5 s）。同机三路代理并行编译时仍实测 0.224 s，余量 **6.7×**；
   测试已含 warm-up + 同夹具预热切，避免把首次分配开销算进判据。
2. 请求预算检查点会让**命中检查点的**超预算请求整体失败（422，无可交付几何）而不是跑完再报 504；
   只有**不含几何检查点**的程序才会走“完成但超时”的 504（带 `partial=true` 与结果）。这是“控制”
   而非“事后计量”的代价。四条分支都在同一个用例里钉死；`budget_ms` 是**可选**参数，不传时行为与
   历史完全一致（`spec_parameterization_eval` 全绿即证据）。
3. 删除 `apply_holed_shell` 后，任何既有“靠包围盒出图”的带腔零件会转为 `Err`。本机跑过的
   `aether-kernel`(207)/`aether-kernel-occt`(102)/`spec_parameterization_eval`(9)/`aether-app`(218) 套件
   未出现此类回归（见 §6）；若 Lead 的 Gate-S/FSEC 门禁出现，应视为该用例本身依赖了假几何，需按
   S05 重新定基线，而**不是**恢复包围盒。

**审查后的口径订正（两条，均不改数字）**

1. **任务书 §5 第 3 组的验收映射已由审查更正**：Lead 原任务书写「把 `ensure_shell_removed_material`
   改回 `Ok` → 超厚内腔用例变红」。审查实测（R4）**不成立**——改回 `Ok` 只会让**重抽壳**用例变红
   （`t=5 returned Ok with volume 148000.000`），**超厚内腔**用例仍绿；后者是被 `has_cavities → Err`
   ＋ 删除 `apply_holed_shell` 钉住的（审查 R3：`healing.rs` 整文件退回基线 → 两用例全红）。
   后续代理**不得**照原映射验收；请按本节与 `REVIEW.md` §5 的 R3/R4 结论执行。
2. **`fixed = 6` 的计数口径 = 交付量**（见 §2 计分口径）。其中第 ③ 项（`shell_signed_distance` 符号
   反转）**没有对应登记缺陷项**，是本 WP 途中被 ① 暴露的潜伏缺陷；按登记缺陷量计会把 §3 那条 panic 的
   真根因漏掉。数字**未**为凑数调整：②（纵深防御守卫）与 ③（真根因）分开计，因为二者是不同层次的修复，
   且都有独立判据。

**审查结论与处置**（`REVIEW.md`：有条件可信、0 阻塞）

| 审查项 | 结论 | 本轮处置 |
|---|---|---|
| P1 REPORT 把 504/422 写反 | 需订正 | 已改正 §1 (d)、§2 第 12 行、§5 风险 2；全文 `504`/`422` 逐处核对（见 §2 第 12 行的四条实跑） |
| P2 504 分支无确定性用例 | 需补 | 新增分支③“无几何检查点的程序 + 1 ns 预算 → 504 + `partial=true` + 体积 400000”，并给 504 载荷加 `partial`/`partial_reason`（不再只靠 `error` 文本区分） |
| P3 panic 归因过强 | 需改正 | §1 (c)-1 加“归因订正”块、§2 第 2 行、§3 注记、§5 本条；三条守护一条未删，另补 `a_non_finite_or_out_of_range_polygon_vertex_is_refused_by_name` 直接覆盖守卫 |

**需要 Lead 决策**

- 无（按 `partial → 完成` 记账：4 条判据全部通过；3 条 not_covered 均已注明责任 WP 或写域边界）。
  可选跟进：`WP-K11` 遗留的 Gate-S 草案 `C-AUDIT-M20-disc32-performance`（阈值 2.0 s，当时 FAIL）
  现在应转 PASS，请 Lead 在 Gate-S 轮次复跑确认；`R03` 体积上限请留给 `WP-18.5`。

## 6. 复跑命令与结果

```bash
cd /g/newcad/.worktrees/wp-18-4
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-4
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1

cargo fmt --all -- --check                                             # exit 0
cargo clippy -j 2 -p aether-kernel --all-targets -- -D warnings        # exit 0
cargo clippy -j 2 -p aether-kernel --no-default-features --all-targets -- -D warnings  # exit 0
cargo clippy -j 2 -p aether-app --all-targets -- -D warnings           # exit 0
cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings   # exit 0

cargo test -j 1 -p aether-kernel --test wp_18_4_disc32_performance -- --nocapture --test-threads=1
#   [WP-18.4] disc32: 0.224 s (budget 1.5 s), volume 124859.458 mm^3 vs closed form 124859.458 mm^3 (rel 1.748e-15)
cargo test -j 1 -p aether-kernel --test wp_18_4_shell_hardening -- --nocapture --test-threads=1
#   3 passed: re-shell t=2/5 → Err(no material removed); over-thick cavity t=5/6 → Err, t=2 → Ok 21024.792 mm^3;
#             weld-table guard: -2^64 → Err(exceeds ... weld table), NaN/±inf → no panic and never watertight
cargo test -j 1 -p aether-kernel                                        # 207 passed / 0 failed (39 binaries)
cargo test -j 1 -p aether-kernel-occt                                   # 102 passed / 0 failed
cargo test -j 1 -p aether-app --test spec_parameterization_eval         # 9 passed / 0 failed
cargo test -j 1 -p aether-app --lib server::tests::test_evaluate        # budget + S09 两条全绿
#   budget: 200 (2.303 ms) / 422 检查点 (0.4151 ms) / 504 无检查点 (0.1336 ms, partial=true, 体积 400000) / 422 48 孔 (9.6629 ms)
cargo test -j 1 -p aether-app --no-fail-fast                            # 218 passed / 0 failed
```

原始日志（本机 `G:/newcad/target/tmp/wp184/`）：`proven_red.log`、`proven_red_shell.log`、
`probe1.log`、`kernel_final.log`、`occt_final.log`、`spec_param.log`、`app_budget4.log`、
`app_s09.log`、`app_full.log`、`fmt2.log`、`clippy_*.log`。
