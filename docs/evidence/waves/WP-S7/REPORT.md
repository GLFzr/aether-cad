# WP-S7 报告（空件/零间隙/退化拒绝，S02/S15）

- 分支：`task/WP-S7`（worktree `G:/newcad/.worktrees/WP-S7`）
- 基线：`b29d38f`（master）；修复+测试提交 `56fbb9b`
- 构建：默认特性（无 `occt`，纯 Rust `HybridGeometryKernel`），`cargo test -j 1`，
  私有 `CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S7`
- 分类：S 类（诚实性缺陷），目标是把"返回成功但结果错"变成**显式拒绝 + 原因**

## 1. 做了什么（逐条对应 §4.2 WP-S7 的动作 1–5）

1. **空实体（无/零体积）→ `Err`，绝不导出 STEP/STL/IGES。**
   - 构造层：`box`/`cylinder`/`extrude`/`revolve` 构造后经 `validate_constructed_solid`
     检查（顶点、面、三角面、有限正体积），空实体不再获得 handle。
   - 布尔层：`boolean_op` 的结果经 `validate_boolean_result` 检查，空集/零体积 → `Err`。
   - 导出门：新增 `step_io::validate_step_exportable_solid`（无顶点/面无三角/体积非有限/体积≤0
     → `Err`）。`StepPart21Writer::compile_brep_solid_to_stp_string[_colored]`、
     `compile_solid_to_stp_string`、`compile_assembly_to_stp_string` **fail-closed 返回 0 字节**
     （不再产出 1,741–1,801 B 的"合法"空 Part 21 文件）；内核 `write_step` 返回明确原因，
     `require_active_view` → 导出工具拒绝 → HTTP 409（不是 200）。
2. **零间隙求交 → `Err` + 明确语义。** `boolean_intersect` 的结果为空（不相交或零间隙相切）
   时返回：`boolean_intersect('<tag>') produced an empty solid: the operands do not overlap as
   bodies (disjoint, or touching with a zero-gap contact so the intersection encloses no volume);
   an empty intersection is not a body (base volume …, tool volume …)`。
   同样规则覆盖 `boolean_subtract` 把 base 全部吃掉（"the tool removed the entire base solid"）
   与空并集。**不静默给交集/空集**。
3. **退化边（0 长度/重合顶点）→ `Err`（带位置/边 id）。** 新增 `validate_profile_2d`：
   - 零长度边：`extrude('<tag>'): degenerate edge 0 (vertex 0 -> vertex 1) has zero length at
     [0.000000, 0.000000]; consecutive profile vertices must be distinct`
   - 非相邻重合顶点：`coincident vertices i and j at [x, y]; a pinched profile is not a valid
     closed loop`
   - 自交：`self-intersecting profile: edge i (vertex i -> vertex i+1) crosses edge j (vertex j ->
     vertex j+1) at [x, y]`
   - 另拒绝 <3 点、非有限坐标、零面积 profile。
4. **负/零尺寸实体在构造层拒绝（与 WP-S6 的参数校验分层，不冲突）。** WP-S6 在
   `aether-lang` 求值器做**参数**校验；本层在 **kernel 构造/布尔**入口做**实体健壮性**校验，
   即使绕过求值器直接调内核 API（如测试、其它工具）也拒绝：
   `box: dx must be positive, got 0` / `cylinder: radius must be positive` /
   `extrude: distance must be positive` / `revolve: angle must be positive and finite` 等。
5. **正常路径零回归。** 普通 box 仍 200 + 15,604 B STEP；真实过盈求交（两 Ø50 圆柱重叠
   10 mm）仍 200、体积 19,634.954085 mm³（闭式 π·25²·10 = 19,634.954085，相对误差
   < 1e-9）、STEP 13,014 B MANIFOLD、STL 33,093 B；既有 51 个 app 测试 + 54 个 kernel 测试
   全部保持绿（详见 §2）。

改动文件：
- `crates/aether-kernel/src/tessellator.rs`（+302：构造校验、profile 校验、布尔结果校验、
  `write_step` 导出前置检查）
- `crates/aether-kernel/src/step_io.rs`（+62：`validate_step_exportable_solid` + 三个写入口
  fail-closed 守卫）
- 新增测试：`crates/aether-app/tests/wp_s7_degenerate_rejection.rs`（3 例）、
  `crates/aether-kernel/tests/wp_s7_degenerate_rejection.rs`（9 例）

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `zero_gap_intersect_exports_nothing` 绿 | `test result: ok. 3 passed; 0 failed`（该用例 ok；零间隙 422、disjoint 422、导出 stp/stl/igs 全 409；真实重叠 200 控制通过） | `cargo test -j 1 -p aether-app --test wp_s7_degenerate_rejection -- --nocapture` | ✅ 通过 |
| 2 | `empty_solid_never_exports` 绿 | 同上（`box(dx=0)`/`cylinder(r=0)` 均 422；STEP writer 对 0 面/0 体积实体输出 0 字节；真实 box 仍 15,742 B） | 同上 | ✅ 通过 |
| 3 | 两条都有 proven-red | 修复前 app 测试 `FAILED. 0 passed; 3 failed`（exit 101）：零间隙求值 200 + `export/stp` **200 / 1,801 B** FACETED、`export/stl` 200/27 B；`box(dx=0)` 求值 200 + STEP 200/15,452 B；kernel `FAILED. 1 passed; 8 failed`（writer 空实体 1,741 B、零间隙/不相交/吃空 base 均 `Ok(handle)`、退化边/自交/负尺寸均被接受） | 见 §3 | ✅ 通过 |
| 4 | `cargo test -j 1 -p aether-kernel` 全绿 | 11 个测试目标 **63 passed / 0 failed / 0 ignored**（54 既有 + 9 新增），156 s | `cargo test -j 1 -p aether-kernel` | ✅ 通过 |
| 5 | `cargo test -j 1 -p aether-app` 全绿（HTTP 层不许 200） | 15 个测试目标 **54 passed / 0 failed**（51 既有 + 3 新增） | `cargo test -j 1 -p aether-app` | ✅ 通过 |
| 6 | 既有测试一个不少、未改期望值/容差 | `git diff --name-status master...HEAD`：仅 2 个产品文件 M + 2 个**新增**测试文件 A；既有测试文件 0 处修改；容差 0 处修改 | `git diff --name-status master...HEAD` | ✅ 通过 |
| 7 | 格式/静态 | `cargo fmt --all -- --check` exit 0；`cargo clippy -j 1 -p aether-kernel -p aether-app --all-targets -- -D warnings` exit 0 | 见 `docs/evidence/waves/WP-S7/clippy_after_fix.log` | ✅ 通过 |
| 8 | 成功路径零回归 | 普通 box STEP 15,604 B；真实重叠 200 + 闭式解体积；S5 拔模、S1 状态码、catia/chassis 回归用例全绿 | 完整套件日志 | ✅ 通过 |

**报数（§1 口径）**：`fixed = 2`（S02、S15 真修好）；`resolved = 2`（均以"显式拒绝"诚实消解，
S 类允许）；`not_covered = 0`。

## 3. proven-red

修复前判定方式：提交 `56fbb9b` 只把生产代码 `crates/aether-kernel/src/{tessellator,step_io}.rs`
回退到基线 `b29d38f`（`git checkout b29d38f -- <files>`），**新测试保持提交状态**，因此测试
真正打在修复前生产代码上；采集完后 `git checkout HEAD -- <files>` 恢复（worktree 干净）。

```
cargo test -j 1 -p aether-app    --test wp_s7_degenerate_rejection -- --nocapture
exit code = 101  →  test result: FAILED. 0 passed; 3 failed

cargo test -j 1 -p aether-kernel --test wp_s7_degenerate_rejection -- --nocapture
exit code = 101  →  test result: FAILED. 1 passed; 8 failed
```

| 用例 | 修复前输出摘要 |
|---|---|
| `zero_gap_intersect_exports_nothing` | 观测：`evaluate -> 200`（final snapshot vol 0.0 / faces 0）；`stp: 200 (text/plain, 1801 B)` FACETED、`stl: 200 (27 B)`；panic：`a zero-gap intersection has no volume and must not evaluate successfully; got 200 …` |
| `empty_solid_never_exports` | 观测：`box(dx=0)` `evaluate -> 200`；`stp: 200 (15452 B)`、`stl: 200 (841 B)`；STEP writer 空实体 **1,741 B**（`header=true`）；panic：`a zero-size box (volume 0) must not evaluate successfully; got 200 …` |
| `degenerate_and_negative_geometry_is_rejected` | `box(dx=-10)` `evaluate -> 200`（负体积）；panic：`a negative box dimension must be rejected at construction; got 200 …` |
| kernel `boolean_intersect_zero_gap_is_error` | `a zero-gap intersection must be an error, not an empty solid: Ok(4)` |
| kernel `boolean_intersect_disjoint_is_error` | `…: Ok(4)` |
| kernel `boolean_subtract_consuming_the_base_is_error` | `…: Ok(3)` |
| kernel `degenerate_edge_is_rejected_with_location` | `a profile with a zero-length edge must be rejected: Ok(1)` |
| kernel `coincident_non_adjacent_vertices_are_rejected` | `…: Ok(1)`（`signed_vol=1000.00, 8 faces`） |
| kernel `self_intersecting_profile_is_rejected` | `…: Ok(1)`（bow-tie `signed_vol=0.00, 4 faces`） |
| kernel `construction_rejects_non_positive_dimensions` | `a zero box dimension must be rejected: Ok(1)` |
| kernel `step_writer_refuses_degenerate_bodies` | `the STEP writer must emit no bytes for an empty body, got 1741 bytes …` |
| kernel `boolean_union_of_overlapping_bodies_still_succeeds` | 修复前即 green（零回归控制，故意不该变红） |

独立复现（开工第一步，基线 `b29d38f` 干净源码，探针 `wp_s7_probe`，日志
`reproduction_probe_before_fix.log`）：零间隙/不相交求交均 200 + 1,801 B FACETED STEP；
`box(dx=0)` 200 + 2 faces；`box(dx=-10)` **vol=-1000** 200 + MANIFOLD STEP；
`cylinder(r=0)` 200 + 0 faces；`cylinder(h=-10)` vol=-3128.69 200；`extrude(distance=-10)`
vol=-4000 200 + MANIFOLD；bow-tie 自交 profile 200 + vol 0 + MANIFOLD STEP；零长度边被静默"修掉"
后 200。

证据文件：`docs/evidence/waves/WP-S7/{proven_red.json, test_run_before_fix_app.log,
test_run_before_fix_kernel.log, reproduction_probe_before_fix.log, test_run_after_fix_*.log,
clippy_after_fix.log}`。

## 4. 影响面

- 改动 2 个产品文件（+364 行，纯新增校验/守卫），0 行删除既有逻辑；新增 2 个测试文件（12 例）。
- **既有测试：0 修改、0 删除、0 skip/ignore、0 容差放宽、0 期望值变更** →
  `docs/evidence/baseline_changes/ledger.jsonl` **无需新增条目**（本 WP 基线上该目录不存在；
  合并最新 master 后该台账由其它 WP 建立，本 WP 不追加）。
- **契约：0 触碰**（`aether-contracts`、`T15.0b_contract.md` 未动）。
- **`tools/gate_s/**`：0 触碰**（按任务书，Gate-S 用例由后续统一补录任务负责）。
  Gate-S baseline 中与 S02/S15 关联的 23 条用例修复前为 `lie 20 / pass 3`（默认+occt 两构建，
  见 `docs/evidence/gate_s/report_baseline.json`）；修复后的 Gate-S 复跑由 Lead 统一执行，
  本 WP 不改基线。
- 行为影响面（有意变更，均为"拒绝"）：空/零体积实体、零间隙或不相交求交、吃空 base 的
  subtract、负/零尺寸图元、负增长 extrude、非正 revolve 角、自交/退化 profile 从"成功"变为
  非 2xx + 原因。正常建模路径（正尺寸图元、真实重叠布尔、孔/槽/抽壳/拔模/圆角等既有模型）
  的数值与导出字节完全不变（完整套件 + 回归控制用例）。
- **未触碰**：`crates/aether-app/src/server.rs`（WP-S1 的 HTTP 形态原样复用：422/409/501）、
  `brep.rs`/`exact_features.rs`（WP-S3/S4/S5 范围）、`aether-lang`（WP-S6 参数校验范围）。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **occt 特性构建未在本 WP 实测**：任务书完成判据只要求默认构建（`cargo test -p
   aether-kernel` / `-p aether-app`）。occt 路线的空布尔本来就会报错（`boolean produced no
   solid … the tool consumed the base`），且本 WP 的构造/布尔校验位于解析内核入口，occt 回退
   路径仍会收敛到 OCCT 自身错误。**建议 Lead 在合并门禁里跑一次 occt 套件确认**。
2. **零间隙语义选择**：本 WP 选择"零体积交集 = `Err`"（S02 允许 `Err` 或明确语义）。如果下游
   需要"过盈检查"语义（返回 0 体积而非错误），应另开工具/API 显式表达，而不是让
   `boolean_intersect` 返回空实体——本 WP 不在 DSL 层新增语义。
3. **`is_watertight=false` 但体积为正的布尔结果仍被接受**（例如曲面布尔后的网格瑕疵）：
   属 WP-S8/S11 的表示与多连通体范围，本 WP 只拒绝"空/零/负体积"，未收紧 watermark 判据。
4. **构造层校验覆盖范围**：`sweep_profile`/`loft_sections` 的退化输入未加新门（不属 S02/S15
   复现案例；它们已有各自错误路径）。若 Lead 要求 S15 全图元覆盖，可作为后续补强。
5. **与最新 master 的合并**：master 已前进到 `78b17e3`（WP-K3/WP-S3 等），与本 WP 改动的
   2 个文件无交集（`git log b29d38f..master -- crates/aether-kernel/src/{tessellator,step_io}.rs`
   为空），`git merge --no-commit --no-ff master` 无冲突。**合并态复验**（仅本地试验，未提交、
   随后 `git merge --abort`，分支仍为 `56fbb9b`+`8892ee2`）：
   - 新增用例：kernel 9 passed / app 3 passed（0 failed）
   - 全量套件：`cargo test -p aether-kernel` **64 passed / 0 failed**、
     `cargo test -p aether-app` **54 passed / 0 failed**
   - 日志：`test_run_after_merge_master_*.log`（4 份）。
   结论：合并最新 master 后本 WP 的修复与零回归仍成立，门禁可由 Lead 在合并后直接复跑。
