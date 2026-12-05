# WP-S7 报告（空件/零间隙/退化拒绝，S02/S15）

- 分支：`task/WP-S7`（worktree `G:/newcad/.worktrees/WP-S7`）
- 基线：`b29d38f`（master）；首轮修复+测试 `56fbb9b`、证据 `c4380b1`
- **审查轮修复**：合并 master `1db3c0a`（WP-S2/WP-S6/WP0.3/gate-s v2）→ 合并提交 `7c932bc`，
  其中解决 5 处冲突 / 2 个文件，并修复审查 B1（occt 路由）、B3（Gate-S 数字）、B6（容差口径）。
- 构建：默认特性（纯 Rust `HybridGeometryKernel`）与 `--features occt`（`AutoKernel`），
  `cargo test -j 1`，私有 `CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S7`，
  `OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`
- 分类：S 类（诚实性缺陷），目标是把"返回成功但结果错"变成**显式拒绝 + 原因**

## 1. 做了什么（逐条对应 §4.2 WP-S7 的动作 1–5 + 审查轮）

1. **空实体（无/零体积）→ `Err`，绝不导出 STEP/STL/IGES。**
   - 构造层：`box`/`cylinder`/`extrude`/`revolve` 构造后经 `validate_constructed_solid`
     检查（顶点、面、三角面、有限正体积），空实体不再获得 handle。
   - 布尔层：`boolean_op` 的结果经 `validate_boolean_result` 检查，空集/零体积 → `Err`。
   - 导出门：`step_io::validate_step_exportable_solid`（无顶点/面无三角/体积非有限/体积低于
     实体阈值 → `Err`）。写入器三个入口 fail-closed **返回 0 字节**（不再产出 1,741–1,801 B
     的"合法"空 Part 21 文件）；内核 `write_step` / `write_step_with_honesty` 返回明确原因，
     `require_active_view` → 导出工具拒绝 → HTTP 409（不是 200）。
   - **与 WP-S2 D17 的整合（审查 B2）**：守卫搬进 `compile_brep_solid_to_stp_parts`，因此
     `compile_brep_solid_to_stp_string[_colored]` 与 `compile_brep_solid_to_stp_with_honesty`
     共享同一 fail-closed 路径；退化实体得到 `text=""` + `degraded=Unknown` 的 D17 诚实记录
     （带拒绝原因，`schema=None`），D17 的 exact/FACETED 语义原样保留。
2. **零间隙求交 → `Err` + 明确语义。** `boolean_intersect` 的结果为空（不相交或零间隙相切）
   时返回：`boolean_intersect('<tag>') produced an empty solid: the operands do not overlap as
   bodies (disjoint, or touching with a zero-gap contact so the intersection encloses no volume);
   an empty intersection is not a body (base volume …, tool volume …)`。
   同样规则覆盖 `boolean_subtract` 把 base 全部吃掉（"the tool removed the entire base solid"）
   与空并集。**不静默给交集/空集**。
3. **退化边（0 长度/重合顶点）→ `Err`（带位置/边 id）。** `validate_profile_2d`：
   - 零长度边：`extrude('<tag>'): degenerate edge 0 (vertex 0 -> vertex 1) has zero length at
     [0.000000, 0.000000]; consecutive profile vertices must be distinct`
   - 非相邻重合顶点：`coincident vertices i and j at [x, y]; a pinched profile is not a valid
     closed loop`
   - 自交：`self-intersecting profile: edge i (vertex i -> vertex i+1) crosses edge j (vertex j ->
     vertex j+1) at [x, y]`
   - 另拒绝 <3 点、非有限坐标、零面积 profile。
4. **负/零尺寸实体在构造层拒绝（与 WP-S6 分层）。** 合并 master 后：WP-S6 在 `aether-lang`
   求值器与 kernel 构造入口**同一函数**上已有同类守卫，冲突解决采用 **WP-S6 的文案与位置**
   （`create_box: extents must be finite and positive …` / `create_cylinder: … positive …` /
   `extrude_polygon: distance must be a finite positive dimension …`），WP-S7 在其上**只补**
   profile 校验、构造体校验、布尔结果校验、revolve/draft 门与导出门——两 WP 的检查不再重复
   实现，变更行为一致（review B2 机械去重）。
5. **正常路径零回归。** 普通 box 仍 200 + 15,604 B STEP；真实过盈求交（两 Ø50 圆柱重叠
   10 mm）仍 200、体积 19,634.954085 mm³（闭式 π·25²·10 同值）、STEP MANIFOLD、STL 非空；
   默认套件 75+54 passed、occt 套件 100+65+84 passed、0 failed（§2）。
6. **OCCT 路由不得掩盖校验拒绝（审查 B1 修复）。**
   - 新增 `tessellator::INVALID_ARGUMENT_MARKER` 约定：构造参数校验拒绝打标，`AutoKernel`
     在 `create_box` / `create_cylinder` 的回退分支识别到标记即**直接返回拒绝**，不重试 OCCT、
     也不记 fallback（校验失败不是能力缺口）。
   - OCCT 后端 `create_box` / `create_cylinder` 自己拒绝非正 extent：box/radius 沿用 master
     守卫；**negative height 由本 WP 补上**（OCCT 原先把负 height 当"反向拉伸"，会让同一请求在
     回退里成功并得到不同实体——正是 S15 缺陷类）。
   - 新增判据：`validation_error_is_not_masked_by_occt_fallback`（`--features occt`，
     kernel）与 `non_positive_extents_are_rejected_with_explicit_errors`（kernel-occt）。
   - 上轮 §5.1"occt 回退路径仍会收敛到 OCCT 自身错误"是**错误陈述**：实测 `box(dx=-10)` 在
     occt 构建 evaluate 200、volume **+1000**、导出 STEP 200 / 15,386 B（见 §3）。本轮已修。
7. **"实体体积阈值"单一来源（审查 B6）。**
   - 唯一常量 `step_io::DEFAULT_MIN_SOLID_VOLUME_MM3 = 1e-9` + `min_solid_volume_mm3()`
     （环境变量 `AETHER_MIN_SOLID_VOLUME_MM3` 可覆盖，mm³、正、有限）。内核构造/布尔门与
     STEP 写入门**共用**该函数；上一轮 `1e-9 vs <=0` 的两套口径已删除。
   - 口径写进产品文档 `docs/CAPABILITY_SCOPE.md` §1.1：**零间隙判定 = 结果体积阈值，不是距离
     容差**（零间隙交集被拒是因为其封闭体积 ≈ 0）；空交集/零/负尺寸/退化边的用户可见语义也
     在此声明。

改动文件（相对 `1db3c0a` 的净改动见 `git diff --stat 1db3c0a..HEAD`）：
- `crates/aether-kernel/src/tessellator.rs`：构造/profile/布尔/导出门 + invalid-argument 标记
- `crates/aether-kernel/src/step_io.rs`：单一阈值 + `validate_step_exportable_solid` +
  三个写入口 fail-closed（守卫位于 WP-S2 的 `_parts` 路径）
- `crates/aether-kernel/src/auto_kernel.rs`：校验拒绝不回退 OCCT（2 处）
- `crates/aether-kernel-occt/src/primitives.rs`：cylinder 非正 height 拒绝
- 文档：`docs/CAPABILITY_SCOPE.md` §1.1
- 测试：`crates/aether-app/tests/wp_s7_degenerate_rejection.rs`（3 例）、
  `crates/aether-kernel/tests/wp_s7_degenerate_rejection.rs`（10 例，含 1 例 `cfg(occt)`）、
  `crates/aether-kernel-occt/tests/primitives.rs`（+1 例）

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `zero_gap_intersect_exports_nothing` 绿（默认+occt） | 默认 `3 passed / 0 failed`；occt 构建同文件 `3 passed / 0 failed`（零间隙 422、disjoint 422、导出 stp/stl/igs 全 409、真实重叠 200 控制通过） | `cargo test -j 1 -p aether-app --test wp_s7_degenerate_rejection -- --nocapture`；`cargo test -j 1 -p aether-app --features occt --test wp_s7_degenerate_rejection -- --nocapture` | ✅ 通过 |
| 2 | `empty_solid_never_exports` 绿（默认+occt） | 同上（`box(dx=0)`/`cylinder(r=0)` 422；STEP writer 对 0 面/0 体积实体 0 字节；真实 box 仍 15,742 B） | 同上 | ✅ 通过 |
| 3 | 两条都有 proven-red | 默认：修复前 app `FAILED 0/3`（零间隙 200 + **1,801 B** FACETED STEP、stl 27 B；box(dx=0) 200+15,452 B；kernel `FAILED 1/8`）。occt：审查实测 `box(dx=-10)` 200/vol +1000/STEP 200·15,386 B，app 3/3 红；路由判据在 merge-head 代码上 `FAILED 0/1`（`create_cylinder(10,-10)` 返回 `Ok(handle)`） | §3 | ✅ 通过 |
| 4 | `cargo test -j 1 -p aether-kernel -p aether-app`（合并树） | **129 passed / 0 failed**（kernel 75 + app 54） | 该命令原样执行 | ✅ 通过 |
| 5 | occt 套件（审查 B1 要求） | `-p aether-app --features occt`：**65 passed / 0 failed**；`-p aether-kernel --features occt`：**100 passed / 0 failed**；`-p aether-kernel-occt --features occt`：**84 passed / 0 failed** | 三条命令 | ✅ 通过 |
| 6 | 既有测试一个不少、未改期望值/容差 | `git diff --name-status 1db3c0a..HEAD`：产品代码 4 文件 + 文档 1 + 测试 3；**0 个既有用例被修改/删除/跳过**（`kernel-occt/tests/primitives.rs` 只在文件尾部追加 1 个新用例，`0 行删除`，既有断言未动）；容差 0 放宽 | `git diff --name-status 1db3c0a..HEAD` + `git diff --numstat 1db3c0a..HEAD` | ✅ 通过 |
| 7 | 格式/静态 | `cargo fmt --all -- --check` exit 0；`clippy -p aether-kernel -p aether-app --all-targets -D warnings` exit 0；`clippy -p aether-kernel -p aether-kernel-occt -p aether-app --all-targets --features occt -D warnings` exit 0 | 见 `clippy_after_fix.log` / `clippy_occt_after_fix.log` | ✅ 通过 |
| 8 | 成功路径零回归 | 默认 box STEP 15,604 B；真实重叠 200 + 闭式解体积；WP-S1/S2/S3/S5/S6/K1/K3 等既有套件全绿（默认 129 + occt 249 passed） | 完整套件日志 | ✅ 通过 |
| 9 | 与当前 master 合并（审查 B2） | `git merge 1db3c0a` → 5 处冲突 / 2 文件，全部人工解决；合并提交 `7c932bc`；合并树上完成上面的 4/5 复跑 | `git log --oneline -1` | ✅ 通过 |

**报数（§1 口径）**：`fixed = 2`（S02、S15 真修好，含 occt 路径）；`resolved = 2`；
`not_covered = 0`。

## 3. proven-red

### 3.1 默认构建（首轮，commit `56fbb9b` 只回退生产代码到基线 `b29d38f`）

```
cargo test -j 1 -p aether-app    --test wp_s7_degenerate_rejection -- --nocapture
exit code = 101  →  test result: FAILED. 0 passed; 3 failed
cargo test -j 1 -p aether-kernel --test wp_s7_degenerate_rejection -- --nocapture
exit code = 101  →  test result: FAILED. 1 passed; 8 failed
```

| 用例 | 修复前输出摘要 |
|---|---|
| `zero_gap_intersect_exports_nothing` | `evaluate -> 200`（vol 0.0 / faces 0）；`stp: 200 (1,801 B)` FACETED、`stl: 200 (27 B)`；panic：`a zero-gap intersection has no volume and must not evaluate successfully; got 200 …` |
| `empty_solid_never_exports` | `box(dx=0)` `evaluate -> 200`；`stp: 200 (15,452 B)`；STEP writer 空实体 **1,741 B**；panic：`a zero-size box (volume 0) must not evaluate successfully; got 200 …` |
| `degenerate_and_negative_geometry_is_rejected` | `box(dx=-10)` `evaluate -> 200`（负体积）；panic：`a negative box dimension must be rejected … got 200` |
| kernel（9 例中 8 红） | zero-gap/disjoint/base-consumed 布尔 `Ok(handle)`；零长度边/重合顶点/自交/负尺寸 `Ok(handle)`；writer 空实体 1,741 B；union 控制例修复前即绿 |

日志：`test_run_before_fix_{app,kernel}.log`、`reproduction_probe_before_fix.log`
（复现：零间隙/不相交 200 + 1,801 B FACETED STEP；vol −1000；vol 0 仍 MANIFOLD STEP）。

### 3.2 occt 构建（审查 B1，本轮修复）

- **修复前（币分支 `c4380b1`，审查实测 + 本轮同机制复现）**：
  `box(dx = -10)` → `/api/evaluate` **200**，volume **+1000 mm³**，`/api/export/stp` **200 /
  15,386 B**；`cargo test -p aether-app --features occt --test wp_s7_degenerate_rejection`
  **0 passed / 3 failed**。机制：`auto_kernel::create_box` 无条件 OCCT 回退 + OCCT
  `create_box` 接受负 extent → 校验拒绝被回退"变成成功"。
- **路由级红→绿（本轮判据，merge-head 代码 `1db3c0a` 的 `auto_kernel.rs` +
  `kernel-occt/src/primitives.rs`）**：
  ```
  cargo test -j 1 -p aether-kernel --features occt \
      --test wp_s7_degenerate_rejection occt_routing -- --nocapture
  修复前：exit 101，test result: FAILED. 0 passed; 1 failed
          panic: a non-positive cylinder dimension must be an explicit error on the OCCT
                 route too: 1        ← AutoKernel 回退把负 height 变成 Ok(handle)
  修复后：exit 0，test result: ok. 1 passed; 0 failed
  ```
  日志：`occt_proven_red_routing.log` / `occt_after_fix_routing.log`。
- **产品级绿**：合并树上 `cargo test -p aether-app --features occt` 全量 **65 passed / 0
  failed**，其中 `zero_gap_intersect_exports_nothing` / `empty_solid_never_exports` /
  `degenerate_and_negative_geometry_is_rejected` 三例全绿（`box(dx=-10)` 在 occt 路由
  evaluate 422）。

## 4. 影响面

- **写范围（审查 B4，Lead 已追认）**：V3 §4.2 WP-S7 scope 原写 `exact_boolean.rs`/`step_io.rs`；
  Lead 追认把 `tessellator.rs` 纳入本 WP（唯一汇合点：`HybridGeometryKernel` 的构造/布尔 trait
  入口是统一判空的必经位置，`exact_boolean.rs` 只是被调用的子路径，改那里会漏掉非精确/BSP
  路径）。本轮另新增 `auto_kernel.rs`（2 处回退守卫）与 `kernel-occt/src/primitives.rs`
  （1 处 height 守卫），均为审查 B1 要求的最小修复。
- **既有测试：0 个既有用例被修改/删除/跳过、0 容差放宽、0 期望值变更**
  （`crates/aether-kernel-occt/tests/primitives.rs` 只在文件尾部**追加** 1 个新用例，0 行删除）。
  本 WP 修改的测试只有**自己新增的 3 个 app 用例**（审查 B1：把错误文案断言改成后端无关，仍
  要求 non-2xx + 明确原因；`MANIFOLD_SOLID_BREP` 文件形态断言仅默认构建固定，occt 构建改用
  `ISO-10303-21;`）与新增的 2 条 occt 判据；`docs/evidence/baseline_changes/ledger.jsonl`
  无需追加条目。
- **契约：0 触碰**（`aether-contracts`、`T15.0b_contract.md` 未动）。
- **`tools/gate_s/**`：0 触碰**（Gate-S 用例按任务书由后续统一补录任务负责；本 WP 不改基线）。
  **Gate-S 数字订正（审查 B3）**：上一轮写的"23 条 / lie 20 / pass 3"是把整行 JSON 文本里出现
  `S02/S15` 的循环误当 register 关联，**不可复现，已删除**。按 `register_ids` 精确复算
  （`docs/evidence/gate_s/`）：
  - `report_baseline.json`：S02/S15 关联 **15 行，lie 15 / pass 0**
    （总账 pass 49 / refused 4 / lie 78 / unknown 7）；
  - `report_baseline_v2.json`（master v2，141 例）：同样 **15 行，lie 11 / pass 4 / refused 0**
    （总账 pass 67 / refused 2 / lie 60 / unknown 12）。
  修复后的 Gate-S 复跑由 Lead 统一执行（本代理不改 Gate-S 基线）。按 v2 剩余 lie 的构成看，
  `C-SILENT-negative_dim/zero_dim/zero_extrude/huge_dim/tiny_dim`（S15）与
  `C-SILENT-bool_disjoint_intersect/bool_subtract_identical`、`C-AUDIT-S02-empty-export`
  （S02）正是本 WP 修复面，预计复跑后翻绿（以 Lead 实测为准）。
- **行为影响面（有意变更，均为"拒绝"）**：空/零体积实体、零间隙或不相交求交、吃空 base 的
  subtract、负/零尺寸图元、负增长 extrude、非正 revolve 角、自交/退化 profile 从"成功"变为
  非 2xx + 原因；occt 路由同样拒绝。正常建模路径的数值与导出字节不变。
- **额外声明收紧（审查 B7 要求明列）**：`revolve` 拒绝 `angle <= 0` 或 `> 360`（多圈螺旋
  不在支持范围）；`extrude` 拒绝 `|draft| >= 89°`（tan 发散区）。审计案例外，仓库内无使用者，
  属显式声明型收紧。
- **容差口径（审查 B6）**：单一实体体积阈值 `DEFAULT_MIN_SOLID_VOLUME_MM3 = 1e-9`（可经
  `AETHER_MIN_SOLID_VOLUME_MM3` 覆盖），内核构造/布尔与 STEP 写入门共用；**零间隙判定 = 结果
  体积阈值而非距离容差**，已写入 `docs/CAPABILITY_SCOPE.md` §1.1 与代码注释。
- **未触碰**：`crates/aether-app/src/server.rs`（WP-S1 的 422/409/501 形态原样复用）、
  `brep.rs`/`exact_features.rs`（WP-S3/S4/S5 范围）、`aether-lang`（WP-S6 范围）。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **occt 门已实测**（本轮）：默认 129 passed、occt app 65 / kernel 100 / kernel-occt 84
   passed，全部 0 failed；上一轮 §5.1 的错误陈述已在 §1.6 订正。
2. **零间隙语义选择**：本 WP 选择"零体积交集 = `Err`"（S02 允许 `Err` 或明确语义）。这意味着
   `s10c_asm_clearance` 这类"用 `boolean_intersect` 当无干涉检查"的旧工作流现在得到显式错误；
   若产品需要"过盈体积 = 0"的查询语义，应另开只读工具/API（例如 `interference_volume` 返回
   0 + `interference:false`），而不是让 `boolean_intersect` 返回空实体。属产品决策，建议 Lead
   记入 D 决策并在能力声明里保留"空交集 = 拒绝"措辞。
3. **近切/相切曲面布尔的 sliver 风险（未验证）**：阈值是体积 1e-9 mm³，BSP 近切可能产生
   体积 >1e-9 的残渣 sliver 而漏判；本 WP 未加接触面/曲率判据，测试未覆盖。建议列入后续 WP
   （S11/K11 或容差体系 K9）。
4. **`compile_assembly_to_stp_string` 的 fail-closed 仍是静默空串**（审查 B8）：任一装配实例
   退化 → 整个装配返回 0 字节，无错误通道；产品 HTTP 路径走 `write_step`（有 Err），demo
   builders 均正体积，不构成 S 类谎言；建议后续 WP 改成显式 Result。
5. **app 判据对导出层的证明是间接的**（审查 B9）：零间隙用例的 409 来自 WP-S1 的 stale-state
   语义；"导出器绝不产出 STEP 字节"由 `empty_solid_never_exports` 直接调 writer 覆盖，报告中
   未把它表述为端到端导出器证明。
6. **Gate-S 用例/复跑**：按任务书未新增 `tools/gate_s/cases/WP-S7_*.json`；Gate-S v2 关联 15 例
   的修复后状态由 Lead 复跑确认。
7. **master 仍在前进**：本轮合并目标是审查时点 `1db3c0a`；合并完成后 master 又有新提交
   （`30b9899`+）。本分支与最新 master 的再合并由 Lead 按门禁流程处理；本 WP 改动与后续提交
   无文件级交集（`step_io.rs`/`tessellator.rs`/`auto_kernel.rs` 除外，若冲突请按同一原则：
   保留新 master 语义 + 本 WP 守卫）。
