# WP-K9 报告 — 全局容差体系（档 3 / register R24）

> **分支**：`task/WP-K9`（base `ac54ed3` = master 在 W6 派单时的 tip；本 WP 全部提交在本分支）
> **worktree**：`G:/newcad/.worktrees/WP-K9`｜**私有 target**：`G:/newcad/target/WP-K9`
> **契约**：`docs/evidence/T15.0b_contract.md` 文末追加 **Contract v3.7 附录（D20）**（只增不改，+163 行，D1–D19 与 v3–v3.6 正文 0 行改动；合并后与 K8 的 v3.6 附录并存）
> **前置说明**：V3 §4.3 把 WP-K8 列为前置。开工时 K8 尚未合并（D-037 退回补证据）；本包的设计**不依赖** NURBS
> 控制网输入——容差模型是面/边/顶点级的，`AnalyticalSurface::NurbsPatch` 作为已有变体按同一默认规则取容差
> （见 §4 not_covered 第 4 条）。K8 后来补齐证据并被合并（D-042，master `8a4528e`），本分支在收尾时 `git merge master`
> 一并合入（提交 `4df6b71`，无产品代码冲突：契约附录 v3.6 保留在 v3.7 之前，trait 两组新增方法并存）。

---

## 1. 目标与范围（逐条对应 V3 §4.3 WP-K9 行的动作）

V3 §4.3 WP-K9 行：目标「每实体/边容差、传播、缝合/修复」，判据 `tolerance_propagates_through_boolean`，scope「内核」。

开工前的真实状态（不是"没有容差"，而是"没有**挂在实体/边上、会随操作传播**的容差"）：

| 现状 | 证据 |
|---|---|
| 全仓**没有实体级/边级容差，也没有任何传播**；只有两类"口径容差"：①**面片/弦差**口径（A07 的 `FacetTolerance`/`FacetToleranceReport`、`EXACT_TESSELLATION_CHORD_TOL_MM = 0.05`、`profile2d` 的弦差参数）——它们描述三角化误差，不描述实体位置精度；②解析几何管线的两条数值常量 `brep.rs` 的 `BSP_EPS = 1e-4`、`VERTEX_WELD_TOL_MM = 1e-4` | `crates/aether-kernel/src/brep.rs:287,572`；`crates/aether-kernel/src/exact_tessellator.rs`（A07） |
| `TopoVertex::tolerance` / `TopoEdge::tolerance` 存在，但**每个构造点都写死 `1e-7`**、没有读取路径、没有面级/体级容差 | `crates/aether-kernel/src/exact_brep.rs`（16 处 `tolerance: 1e-7`） |
| 布尔/变换/缩放/缝合都不改变容差，也不产生任何容差记录 | 全仓 `grep tolerance` 无传播逻辑 |
| 快照 `ConstructiveStepSnapshot` 没有容差字段 | `crates/aether-contracts/src/lib.rs`（D17 五字段之后为空） |
| 没有任何"缝合"入口：`sew` 只存在于 `cadrum::Solid::sew`（OCCT 侧），解析内核没有 | `vendor/cadrum/src/lib.rs:230` |

**范围**：内核（`aether-kernel`）为容量主体；为让容差"可观测"而必须触及的契约面（新增类型 + 2 个带默认 `Err` 的 trait 成员 +
快照 1 个 additive 字段）按 **D-016/D-017/D-025/D-033 先例**以"只增不改"附录形式落地，并在 §4 全部列名。

## 2. 实现要点

### 2.1 容差模型与报告（契约 D20.1）

新模块 `crates/aether-kernel/src/tolerance.rs`：

* `ToleranceModel`：`solid_tolerance_mm` + `face/edge/vertex` 三张 `BTreeMap<u32, f64>` + `source`（8 种来源枚举）。
  每实体容差是**可选覆盖**，未显式给出的实体继承体级值，**不是 0**。
* `ToleranceModel::for_solid()`：按**几何**而非按遗留字段推导——精确 B-Rep → `1e-9`；纯平面三角体 →
  `1e-9`（它就是坐标描述的那个多面体）；含曲面三角面 → 弦差 `0.05`。B-Rep 里那条历史 `1e-7` 记录**不并入**
  决策容差，由 `stored_topology_tolerance_mm()` **单独报告**（把两者混为一谈会把解析内核的闭式精度从 1e-9 误报成 1e-7）。
* 契约报告 `ToleranceReportContract`（`aether-contracts/src/contract_v3_7.rs`）：九键，`validate()` 强制
  有限 / `>0` / `<=1.0 mm` / `max_entity_tolerance_mm` **等于实际最大值**——不夹取、不利他。

### 2.2 合并规则（契约 D20.2，每条有实测数字）

| 场景 | 规则 | 实现点 |
|---|---|---|
| 布尔 | `max(base, tool) + 1e-9`（**不是 min，也不是 a+b**；n 次链按 n×1e-9 线性增长不重置） | `ToleranceModel::propagate_boolean`；`HybridGeometryKernel::boolean_op` 在结果句柄上写回；`AutoKernel` 按归属路由 |
| 刚体变换 translate/rotate | 保持（等距不引入误差） | `after_isometry` + `tessellator.rs` 的 translate/rotate |
| 缩放 | `× |factor|`；`factor<=0`/非有限 → `Err` | `after_scale` + `scale_solid` |
| 缝合 | 抬到**实测吸收残差**，不是目标容差 | `ToleranceModel::absorb` |
| 判等 | 点重合 `<= decision_tolerance_mm`；**边属于面 = tol(edge)+tol(face)** | `points_coincide` / `edge_belongs_to_face` |

**容差真的参与判定**（不是只存字段）：新增 `boolean_with_tolerance(...)`——显式按容差决策的布尔。两操作数在
合并决策容差内不可区分时，`union` 返回基准体并**报出** `duplicate_operand / operand_bbox_delta_mm /
operand_volume_delta_mm3 / warning`；其余情形照走精确布尔，并把传播后的容差**写进结果 B-Rep 的
`TopoVertex`/`TopoEdge` 存储字段**（`stored_entities_updated` 报数）。默认路径 `boolean_brep` 逐字节未改。

### 2.3 缝合/修复（契约 D20.3）

`find_gaps()`：用既有 `diagnose_triangle_mesh_open_edges` 枚举开口半边，按"反向端点残差最小"贪心配对
（同一圈相邻边通过共享顶点排除），输出每条缝的两条半边 + **实测残差**。

`sew_solid(solid, target)`：
* `residual <= target` → 焊接（顶点并到均值、重建面/边/体积/manifold 判定），计入 `gaps_absorbed`；
* 否则保留、计入 `gaps_remaining`，`max_residual_mm` 记录最大残差，`status != Sealed` **且必须带 `warning`**；
* 一条也没吸收时**几何原样返回**（不移动顶点、不丢精确 B-Rep），只报 `not_sealed + warning`；
* 重建**不复用** `build_brep_solid_from_polys`：后者按 `1e-4 mm` 自动焊接，会把刚被判为"剩余"的缝静默焊死
  （把 `1e-6` 目标下的失败变成功）——这是本模块最危险的一处"假修好"，已在实现里绕开并在注释中写明。

### 2.4 可观测（契约 D20.5）

* trait 新增 `tolerance_report(handle)` / `sew_solid(handle, target)`，**默认 `Err`**（D17 规则 1：做不到必须拒绝）；
  解析内核、OCCT 内核（`cadrum::Solid::sew`）各自实现，`AutoKernel` 按句柄归属路由，不造桥、不写 `FallbackRecord`。
* 快照新增 `tolerances: Option<ToleranceReportContract>`（`#[serde(default)]`，JSON 键 `tolerances`），
  两个后端都填：解析 → 模型；OCCT → `Precision::Confusion 1e-7` + `note` 说明逐实体不可用。
  **这就是"进 snapshot/报告"的落点**：`/api/evaluate` 响应里每一步都带它。

### 2.5 改动文件（写范围逐条列名）

| 文件 | 改动 | 性质 |
|---|---|---|
| `crates/aether-kernel/src/tolerance.rs` | 新增 ~1660 行 | 容差模型 / 合并规则 / 判等谓词 / 缝合与修复 / 契约投影 / 9 条单元测试 |
| `crates/aether-kernel/src/tessellator.rs` | +131/−7 | 每句柄容差状态（`alloc_solid` / `tolerance_model` / `set_tolerance_model` / `sew_solid_report`）、布尔传播写回、translate/rotate/scale 规则、快照填 `tolerances`、两个 trait 成员实现 |
| `crates/aether-kernel/src/lib.rs` | +3 | `pub mod tolerance` |
| `crates/aether-kernel/src/auto_kernel.rs` | +36 | 两个新 trait 成员按句柄归属路由（不造桥、不写 `FallbackRecord`） |
| `crates/aether-kernel-occt/src/lib.rs` | +83 | `tolerance_report`（体级 `Precision::Confusion` + note）/ `sew_solid`（`cadrum::Solid::sew`）两处实现（含无 occt 的显式拒绝壳） |
| `crates/aether-kernel-occt/src/mesh.rs` | +32/−2 | OCCT 快照填 `tolerances` |
| `crates/aether-contracts/src/contract_v3_7.rs` | 新增 254 行 | D20 契约类型 + `validate()` |
| `crates/aether-contracts/src/lib.rs` | +51 | 模块与再导出、`GeometryKernelTrait` 两个带默认 `Err` 的成员、快照 `tolerances` 字段 |
| `crates/aether-assembly/src/{dfm,fea_lite}.rs`、`crates/aether-mcp/src/server.rs`、`crates/aether-render/src/{headless_vlm,visual_diff}.rs` | **6 处字面量、各 +1~2 行**（`aether-mcp/src/server.rs` 两处） | **纯机械**：快照结构体字面量补 `tolerances: None`（合成快照，不描述真实几何结果） |
| `crates/aether-kernel/tests/wp_k9_tolerance.rs` | 新增 452 行（7 测试） | 内核判据 |
| `crates/aether-contracts/tests/contract_v3_7.rs` | 新增 277 行（6 测试） | 契约面钉住 |
| `crates/aether-app/tests/wp_k9_tolerance_product.rs` | 新增 226 行（6 测试） | `/api/evaluate` 产品面 |
| `crates/aether-kernel-occt/tests/wp_k9_tolerance_occt.rs` | 新增（4 测试，review S2） | OCCT `tolerance_report`/`sew_solid` 运行时 |
| `crates/aether-kernel/tests/wp_k9_tolerance_auto.rs` | 新增（2 测试，review S2） | `AutoKernel` 两个新成员的路由 |
| `docs/evidence/T15.0b_contract.md` | +163 行（文末追加） | Contract v3.7 附录（D20），既有条款 0 行改动 |
| `docs/evidence/waves/WP-K9/**` | 新增 | 五件套（REPORT / proven_red / gate_s 草案 / fixtures / raw 20 份日志） |
| `docs/evidence/gate_s/case_change_records/WP-K9.json` | 新增 85 行 | Gate-S 变更记录 |

**没有碰的**：`tools/gate_s/**`（0 行）、`crates/aether-kernel/src/brep.rs` 的既有常量与默认布尔路径（0 行）、`crates/aether-lang/**`（0 行）、
既有测试的期望值/容差（0 条）、既有测试删除或 `#[ignore]`（0 条）。

## 3. 证据（命令 + 输出 + 数字）

> 全部日志在 `docs/evidence/waves/WP-K9/raw/`；原始红证据见 `proven_red.json` 与 §3.4。

### 3.1 判据测试 `tolerance_propagates_through_boolean`（V3 该行判据名）

`crates/aether-kernel/tests/wp_k9_tolerance.rs::tolerance_propagates_through_boolean`

| 断言 | 实测 |
|---|---|
| 操作数容差 | base `1e-9` mm（`analytic_exact`），tool `5e-5` mm（`declared`） |
| 结果容差 | `5.0001e-5` mm（`5.000100000000e-5`）= `max(1e-9, 5e-5) + 1e-9`（abs 误差 `< 1e-18` 通过） |
| 不是 min | 结果 `> 4.9e-5`（取 min 会得到 1e-9，测试即红——见 §3.4 变异 A） |
| 不是相加 | 结果 `< 5.1e-5`（`5e-5+5e-5=1e-4` 会红） |
| 写入 B-Rep | `stored_entities_updated > 0`，结果 `exact_brep` 的**每个**顶点容差都等于 `5.0001e-5`（`5.000100000000e-5`） |
| 链式累加 | 第二次布尔：`5.0002e-5`（`5.000200000000e-5`；每操作 +1e-9，不重置） |
| 判据测试单独跑 | `cargo test -j 1 -p aether-kernel --test wp_k9_tolerance tolerance_propagates_through_boolean` → `1 passed`（`raw/criterion_tolerance_propagates_through_boolean.log`） |

### 3.2 容差参与判定（"容差收紧后布尔行为改变"）

`boolean_outcome_depends_on_the_declared_tolerance`：同一对相差 `5e-4 mm` 的盒子（100×80×50 vs 100.0005×80×50）：

| 声明容差 | `duplicate_operand` | 结果体积 | 说明 |
|---|---|---|---|
| `1e-3 mm` | `true`（bbox delta `5.000e-4`，warning 存在） | `400000.000000` mm³ | 容差相对并集：在声明精度内是同一个零件 |
| `1e-9 mm` | `false` | `400002.000000` mm³ | 真布尔 |
| 差值 | — | **`2.000000` mm³**（测试断言与 2.0 相差 < 1e-2） | 容差改变了布尔的行为，不是只存字段 |

### 3.3 其余判据与测试清单（新增 35 条，全部绿）

| 位置 | 测试 | 钉住什么 | 结果 |
|---|---|---|---|
| `aether-kernel --test wp_k9_tolerance` | `tolerance_propagates_through_boolean` | **判据**：max+1e-9、写回 B-Rep、链式累加 | 通过 |
| 同上 | `boolean_outcome_depends_on_the_declared_tolerance` | 容差参与布尔决策（2 mm³ 差） | 通过 |
| 同上 | `tolerance_survives_transform_and_scales_with_scale` | 等距保持 / 缩放 ×2.5 → `2.5e-9` / 未知句柄 `None` | 通过 |
| 同上 | `tolerance_propagates_through_the_kernel_boolean_handle` | 规则在 `GeometryKernelTrait::boolean_op` 句柄路径同样成立（`2e-9`，source `propagated_boolean`） | 通过 |
| 同上 | `sew_reports_absorbed_remaining_and_max_residual` | 闭合体 0 缝；`5e-5` 缝在 `1e-4` 目标下吸收 4/4、残差 0；`1e-6` 目标下 0 吸收、剩 4、残差 `5e-5`、带 warning；非法目标 `Err` | 通过 |
| 同上 | `tolerance_drives_point_and_edge_face_equivalence` | 点判等随容差翻转；边属于面用**容差之和**（6.5e-6 过 / 7.5e-6 不过） | 通过 |
| 同上 | `reported_gaps_carry_both_half_edges` | 每条缝报出两侧半边与实测残差 `5e-5` | 通过 |
| `aether-kernel --lib tolerance::` | 9 条单元测试（`--lib tolerance` 过滤器另匹配 1 条既有 `profile2d` 测试，故日志是 10 passed） | 默认值（1e-9/1e-7/0.05 有据）、每实体覆盖、非法模型拒绝、sew 吸收/拒绝/部分成功、合并规则数字、判等谓词 | 10 passed |
| `aether-contracts --test contract_v3_7` | 6 条契约测试 | 默认值、报告校验（0/NaN/负/超上限/max 不一致 全拒）、sew 报告不许谎报 sealed、九键冻结 + serde 往返、快照键可选、trait 默认**拒绝**（错误文本含 D20.1/D20.3） | 6 passed |
| `aether-kernel-occt --features occt --test wp_k9_tolerance_occt` | 5 条 OCCT 运行时测试（review S2 + 复审轮 2 的"单面闭合体不可缝合"） | 体级 `1e-7/occt_default` + 空逐实体表 + note 点名 `BRep_Tool::Tolerance`；未知句柄拒绝；**真缝合**：`cadrum::Solid::sew` 对闭合盒返回新句柄、体积不变、`accounting = unavailable`；非法目标/未知句柄 `Err` | 4 passed |
| `aether-kernel --features occt --test wp_k9_tolerance_auto` | 2 条 AutoKernel 路由测试（review S2） | 容差报告按句柄归属路由（analytic `1e-9` / OCCT `1e-7`，不因构建开关改变）；缝合在 analytic 句柄上留 `accounting=complete`、在 OCCT 句柄上留 `unavailable`；两种路由都不写 `FallbackRecord`；未知句柄拒绝 | 2 passed |
| `aether-app --test wp_k9_tolerance_product` | 6 条产品面测试 | `/api/evaluate` 快照携带 `tolerances`；解析 `1e-9/analytic_exact`；布尔步 `2e-9/propagated_boolean`；不改交付（体积 400000、面/边元数据照旧）；OCCT 构建下普通盒仍是 `analytic_exact`（按句柄归属而非构建开关）；OCCT 拥有体（真圆角）报 `1e-7/occt_default` + `note` 含 `BRep_Tool::Tolerance`；随本 WP 交付的 fixture 三步数字 `[1e-9, 1e-9, 2e-9]` | 6 passed |

### 3.4 proven-red（红基线 + 破坏性验证）

**红基线 commit `ac54ed3`**（master，WP-K9 分支起点）：保留新测试文件、把产品源码回退到 base（`lib.rs`/`tessellator.rs` 回退 +
移走 `tolerance.rs`），`cargo test -j 1 -p aether-kernel --test wp_k9_tolerance` →

```
EXIT=101
error[E0432]: unresolved import `aether_kernel::tolerance`
error[E0433]: cannot find `tolerance` in `aether_kernel`
error[E0599]: no method named `tolerance_model` found for struct `HybridGeometryKernel`
```

这是**编译红**，且是诚实的红：base 上既没有容差模型、也没有任何容差状态（`raw/proven_red_baseline.log`）。

**破坏性验证**（把实现改坏 → 测试必须变红，改回 → 复绿）：

| 变异 | 改了什么 | 结果 | 日志 |
|---|---|---|---|
| A `mutation_min_rule` | `propagate_boolean` 的 `.max()` 改 `.min()`（"容差只存/取乐观操作数"） | exit 101，`tolerance_propagates_through_boolean` 红 | `raw/mutation_min_rule.log` |
| B `mutation_silent_sew_success` | 一条缝也没吸收时仍报 `gaps_absorbed=found / status=sealed / warning=None`（静默修好） | exit 101，`sew_reports_absorbed_remaining_and_max_residual` 红 | `raw/mutation_silent_sew_success.log` |

两处变异均按 `git checkout HEAD -- <file>` 复原后复绿（`raw/green_criterion.log`，exit 0）。

> **review S1 复核**：两份变异日志已在**代码定稿树**上重跑，日志头写 `TREE=<sha>`（`raw/mutation_min_rule.log`、
> `raw/mutation_silent_sew_success.log` 第 2 行）；panic 行号与最终树一致（`wp_k9_tolerance.rs:57` / `:285`）。
> 缺陷：第一次提交的日志取自 `24eec56`（行号 `57`/`280`），本审要求正是指这一点，现已消除。

### 3.5 两构建状态

| 门 | 命令 | 结果 |
|---|---|---|
| fmt | `cargo fmt --all -- --check` | exit 0（`raw/fmt_check.log`） |
| clippy | `cargo clippy -j 1 --workspace --all-targets -- -D warnings` | exit 0（`raw/clippy_workspace.log`） |
| 默认（产品 occt） | `cargo test -j 1 --workspace` | 见 §3.6 |
| 解析（`--no-default-features`） | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-lang -p aether-mcp --no-default-features` | 见 §3.6 |

### 3.6 套件实测（最终 tip）

| 门 | 树 | 命令 | 实测 |
|---|---|---|---|
| 默认（产品 occt）全套件 | `TREE` | `cargo test -j 1 --workspace` | **136 个测试二进制 / 825 passed / 0 failed / 0 ignored**，exit 0（`raw/test_workspace_default.log`） |
| 解析（`--no-default-features`，D-032 口径） | `TREE` | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-lang -p aether-mcp --no-default-features` | **87 个测试二进制 / 438 passed / 0 failed**，exit 0（`raw/test_analytic.log`） |
| OCCT crate 套件 | `TREE` | 已包含在上面两条中（`aether-kernel-occt` 的 `default = ["occt"]`，其 63 名在默认套件里） | 0 failed |
| 本包判据（默认构建） | `TREE` | `cargo test -p aether-kernel --test wp_k9_tolerance` | 7 passed（`raw/green_kernel_criterion.log`） |
| 本包判据（解析构建） | `TREE` | `cargo test -p aether-kernel --no-default-features --test wp_k9_tolerance` | 7 passed（`raw/green_kernel_nocct.log`） |
| 产品面（默认构建） | `TREE` | `cargo test -p aether-app --test wp_k9_tolerance_product` | 6 passed（`raw/green_product.log`） |
| 产品面（解析构建） | `TREE` | `cargo test -p aether-app --no-default-features --test wp_k9_tolerance_product` | 4 passed（2 条 `#[cfg(feature="occt")]` 按设计不编译；`raw/green_product_nocct.log`） |
| 契约面 | `TREE` | `cargo test -p aether-contracts --test contract_v3_7` | 6 passed（`raw/green_contract.log`） |
| OCCT 运行时（review S2） | `TREE` | `cargo test -p aether-kernel-occt --features occt --test wp_k9_tolerance_occt` | 5 passed（`raw/green_occt_tolerance_runtime.log`） |
| AutoKernel 路由（review S2） | `TREE` | `cargo test -p aether-kernel --features occt --test wp_k9_tolerance_auto` | 2 passed（`raw/green_auto_kernel_routing.log`） |
| 判据单独一次 | `TREE` | `cargo test -p aether-kernel --test wp_k9_tolerance tolerance_propagates_through_boolean` | 1 passed（`raw/criterion_tolerance_propagates_through_boolean.log`） |

上表所有 `TREE` = **`dfa4fb7`**（`dfa4fb7668afb89b2e25c305ced04de8a95c871c`，`raw/final_tree.txt` 记录；**每份 raw 日志第 1 行逐份带该 sha**，本轮全量套件、定向绿日志、`clippy_workspace.log`（11 个 crate `Checking`）、两份变异日志、`post_merge_k9_targets.log` 全部在同一棵树上产出；唯一不带 TREE 头的是红基线 `proven_red_baseline.log` / `proven_red_protocol.txt`，其正文自带 base `ac54ed3`）。代码自 `982f2c0` 起未再改动（其后提交只改证据/草案/测试与 rustfmt）；默认套件的 762 → 825 增量来自本包 35 条新测试、审查两轮补的运行时测试，以及合并进来的其它 WP（K8/K11/I8/X1 等）的测试。**改动的既有测试：0 条**（无删除、无 `#[ignore]`、无期望值/容差变更）。
新增测试属性 **35** 条（`crates/aether-kernel/src/tolerance.rs` 9 + `crates/aether-kernel/tests/wp_k9_tolerance.rs` 7 +
`crates/aether-contracts/tests/contract_v3_7.rs` 6 + `crates/aether-app/tests/wp_k9_tolerance_product.rs` 6 +
`crates/aether-kernel-occt/tests/wp_k9_tolerance_occt.rs` 5 + `crates/aether-kernel/tests/wp_k9_tolerance_auto.rs` 2，后两组为 review S2 补的运行时测试）。
注：`wp_k9_tolerance_auto.rs` 是 `#![cfg(feature = "occt")]`。**它确实在工作区默认（occt）套件里运行**（`raw/test_workspace_default.log` 里该二进制 `2 passed`）——因为 `cargo test --workspace` 会因 `aether-app` 的默认 `occt` feature 统一启用 `aether-kernel/occt`；只有在解析套件`--no-default-features` 里它才是 0 tests。`aether-kernel-occt` 的 `default = ["occt"]`，其 5 条也在默认套件里。

> **post-merge 复核**：两轮审查之间 master 多次前进（WP-S8/K11 对 `crates/aether-kernel/src/tessellator.rs` 的 +97/−3、
> WP-I8 的 gear、WP-X1/SLIE 的 Gate-S 与证据）。最终合并树 tip `7483bb6` 上**重跑本包全部判据**：fmt 与 7 条内核判据
> （默认+解析）、6 条契约、6+4 条产品面、5 条 OCCT 运行时、2 条 AutoKernel 路由，**8/8 条命令全绿**
> （`raw/post_merge_k9_targets.log`，首行 `TREE=7483bb6`）。该合并对本包文件的唯一改动是 master（`c6e9dbf` 的 clippy
> 解析卫生）给 `wp_k9_tolerance_product.rs` 顶部加的一行 `#![cfg_attr(not(feature = "occt"), allow(dead_code))]`——
> 纯 lint 属性，不改任何断言或行为。
> 上表的全量套件日志对应 `dfa4fb7`（最终一轮全量门禁树）；K9 专属判据已在合并树 `7483bb6` 上复证。

> **合并说明**：分支在 `ac54ed3` 开工；期间 master 前进（WP-K8 NURBS 合并，D-042）并修了 fixture 的 CRLF 门禁（D-041）。
> 本包最后 `git merge master`（提交 `4df6b71`），契约附录按时间顺序保留 v3.6（K8）→ v3.7（本包），trait 两组新增方法并存。
> 第 W6 轮首次跑全套件时**唯一**一条红是 `unreadable_dxf_iges_is_explicit`（WP-D6 的测试，因新 worktree 把 LF fixture 检出成 CRLF 而失败），
> master 的 `.gitattributes` 已给出 `docs/evidence/waves/**/fixtures/** -text` 的根治；本 worktree 按该规则重新检出 fixture 后，
> 该测试与整套件均绿。审查第一轮修复后的本轮复跑：**131/131 与 82/82 二进制全绿、0 failed**（见 `raw/test_workspace_default.log`、`raw/test_analytic.log`）。

## 4. 诚实边界（fixed / resolved / not_covered）

### fixed（本包真做出来、可核的能力）

1. **每实体/每边容差模型**（`ToleranceModel`，含 face/edge/vertex 三张表 + 8 种来源），默认值有据：
   解析 `1e-9`（闭式 f64，本仓精确断言 `rel<=1e-12`）、OCCT `1e-7`（`Precision::Confusion`）、面片体 `0.05`（弦差）。
2. **传播规则**（布尔 `max+1e-9`、等距保持、缩放 `×|factor|`、缝合抬到实测残差、判等用两者之和），每条有实测数字与测试。
3. **容差参与判定**：`boolean_with_tolerance` 的 `duplicate_operand` 决策随容差翻转，实测结果体积差 `2 mm³`；
   传播值写进结果 B-Rep 的存储字段（`stored_entities_updated`）。
4. **缝合/修复**：`find_gaps` + `sew_solid` 按目标容差吸收并报 `gaps_found / gaps_absorbed / gaps_remaining /
   max_residual_mm / vertices_merged / status / warning`；吸收后重建为水密体（实测体积 `400000.4` = 100×80×(50+5e-5)）。
5. **可观测**：新 trait 成员 + 快照 `tolerances` 字段 + `/api/evaluate` 产品面断言；OCCT 侧 `cadrum::Solid::sew` 真接线。
6. **契约只增不改**：Contract v3.7 附录 D20（文末追加，既有条款 0 行改动；与 K8 的 v3.6 附录并存、按时间排序）。

### resolved（以"显式"消解的条目）

* **R24 的"容差不可观测"半边**：由快照字段 + trait 报告消解（不再是内部字段）。
* **R24 的"缝合结果不可核"半边**：解析后端消解（四项计数 + 残差）；OCCT 后端**部分消解**——`cadrum::Solid::sew`
  能给出"是否单闭合壳"的真答案，但逐缝计数不可得：四个计数因结构体必填而**确实是 0**，诚实性由
  `accounting = "unavailable: <原因>"` 字符串承担（**它声明这些 0 是"不可测"，不是"没有缝"**）。
  这一点容易读错，故在 `SewReportContract` 的字段文档里也写死了同一句。

### not_covered（明确不做 / 做不到，逐条列）

1. **OCCT 的逐实体容差**：`cadrum` 不暴露 `BRep_Tool::Tolerance`，OCCT 归属句柄只能报体级 `1e-7`，
   `face/edge/vertex_tolerances` 为空 + `note` 说明。要补需 fork cadrum 加 FFI（D13 的 C++ 工具链，本阶段不做）。
2. **OCCT 缝合的逐缝记账**：同上，`Solid::sew` 只回答"是否恰好一个闭合壳"（D6），吸收条数/最大残差不可测。
   补充边界（由 `wp_k9_tolerance_occt::occt_refuses_to_sew_single_face_closed_bodies` 钉住）：OCCT 的 Sewing 需要边界边，
   **单面闭合体（球/环面）没有边界边，会被 OCCT 明确拒绝**（"1 faces do not form exactly one closed shell … result
   contains no shell"），而多面体（盒/锥台）可以缝合。这不是缺陷，是 `cadrum`/OCCT 的既有语义，报告与测试都按拒绝处理
   （`Err`，不改写成成功）。
3. **自适应容差 / 装配级公差链（tolerance stack-up）**：不在本包；`WP-I2` 的"公差/GD&T/PMI"是**工程公差**语义，
   与本节的内核几何容差是两个东西，本包未触碰其代码。
4. **NURBS 面的专用容差**：`AnalyticalSurface::NurbsPatch` 按同一默认规则取容差（面片体 → 弦差 0.05），
   没有"控制网误差 / 曲面 G1-G2 连续性容差"的专门建模。WP-K8 的控制网输入已合并（D-042）且本分支已 merge，
   但**本包未对 NURBS 面做任何专门处理或测试**——它走的是与其它曲面面片相同的默认路径。
5. **`BSP_EPS=1e-4` 与 `VERTEX_WELD_TOL_MM=1e-4` 未改成按模型容差驱动**：它们服务于既有解析几何管线的数值稳健性，
   改成容差驱动会改变 82 件装配基线与 STEP 字节（属于需要重基线授权的范围）。D20 提供**并行显式通道**
   （`boolean_with_tolerance` / `sew_solid`），默认路径逐字节不变。
6. **缝合后的精确 B-Rep 重合并**：焊接会移动顶点，结果 `exact_brep = None` 并在报告写明
   `result_representation = "triangle_mesh_weld (exact B-Rep not re-coalesced after welding)"`。重合并属后续工作。
7. **缝合/容差-决策布尔都没有产品入口（DSL/HTTP/MCP）**：本包 scope 是「内核」，没有新增任何 HTTP/MCP 工具。
   * `sew_solid` / `tolerance_report` 经 trait 与固有方法可达（`AutoKernel` 已按句柄归属路由），但**产品级 HTTP 入口不存在**；
   * `boolean_with_tolerance`（按容差决策的布尔，`duplicate_operand` 通道）**全仓只有测试调用**，DSL/HTTP 里没有语法能触发它。
   因此产品面能观测到的只有**报告**（`/api/evaluate` 快照的 `tolerances`），看不到"容差决策布尔"本身。Gate-S 语料也只覆盖报告那一半
   （草案见 `gate_s_cases_draft.json` 的 `notes`）。把它们接进 DSL/HTTP 属后续 WP，不是本包已交付能力。
8. **Gate-S 语料未合入**：`tools/gate_s/**` 属冻结树（WP-K9 未改一行），草案 + `case_change_record`
   交 Lead/gate-fix 审批。所需的驱动改动**只有一条新断言** `snapshot_tolerances`（`model.py` 的
   `ALL_ASSERTION_TYPES` 未收录即 `load_cases` 拒绝）；`evaluate` 步骤的 `json` 记录**早已由冻结驱动实现**
   （`tools/gate_s/driver.py:302`，WP-D5 的 case_change_record 也注明 "evaluate already records both, http does not"），
   本包不需要、也没有申请任何 driver 记录字段。

### 4.9 独立审查第一轮（REVIEW.md, `b6cb0ee`）必修项处置

审查结论「通过（有条件）」；三项必修**全部为证据/草案层，未动产品代码**：

| 必修 | 内容 | 处置 |
|---|---|---|
| **B1** | REPORT/proven_red 6 处传播数字写成 `5.00000010e-5`/`5.00000020e-5`（= `5e-5+1e-12`） | 已按 `raw/mutation_min_rule.log:23` 的实测打印订正为 `5.0001e-5`（`5.000100000000e-5`）/ `5.0002e-5`；判据断言本身一直是 `5e-5 + ANALYTIC_EXACT_TOL_MM`，无需改测试 |
| **B2** | Gate-S 草案 case 3/4/5 与 `case_change_record` 步号与冻结驱动语义不符 | 已按实测重写三条 case（case 3 改用 shipped fillet fixture 的 OCCT-owned 步；case 4 改为「occt 构建下普通 box 仍 analytic_exact」并删掉误用的 `no_stale_state`；case 5 改成 `export` 步 + 标量 `export_bytes_gt` + `iso_b0_box` 真体积 750000），`case_change_record` 的 `snapshots/1` → `step_index 2`；详见 `gate_s_cases_draft.json` |
| **B3** | "`evaluate` 的 `json` 记录未实现"是假陈述 | 已改为"只需新增断言 `snapshot_tolerances`；`json` 已由 `driver.py:302` 记录"（§4 #8、草案、record 三处） |

建议项处置：**S1** 两条变异在代码定稿树上重跑，日志头带 `TREE=<sha>`，行号与最终树一致（`57`/`285`）；
**S2** 新增 6 条运行时测试（`wp_k9_tolerance_occt.rs` 4 条：体级报告/真缝合/非法目标/未知句柄；
`wp_k9_tolerance_auto.rs` 2 条：AutoKernel 按句柄归属路由 + 不写 `FallbackRecord`），并把实测到的
"单面闭合体无法缝合"写入 not_covered #2；**S3** 已加入 not_covered #7（缝合与容差决策布尔都无产品入口）；
**S4** 契约附录"四字段/五键"统一为**九键**（含测试名 `tolerance_report_carries_the_frozen_nine_key_shape`）；
**S5/S6/S7** 已按上表措辞订正；**S8** clippy 日志改为 `touch` 全部 workspace crate 源码后重跑，
带"命令 + TREE + 逐 crate `Checking`"的完整日志（不是缓存尾部摘录）。

### 4.10 独立审查复审轮 2（REVIEW.md，对象 `018024f` / 修复分支 tip `fc2935f`）

复审判定 **可信（PASS）**，轮 1 的 B1/B2/B3 全部关闭；唯一必修 **N1**（Gate-S 草案级）与 5 条文字/证据建议本轮处理：

| 项 | 内容 | 处置 |
|---|---|---|
| **N1** | case 3 的 `representation:"MANIFOLD"` 只读导出步骤字节，而该 case 只有 evaluate 步 → 恒 absent/UNKNOWN | 已给 case 3 加 `{"op":"export","kind":"stp"}` 步（并补标量 `export_bytes_gt: 1000`）；复审实测同 fixture 导出 200 / 32371 B / `MANIFOLD_SOLID_BREP`=1 / `FACETED_BREP`=0，加后即可 PASS。草案与 `case_change_record` 同步 |
| 建议 1（S2 表述过头） | "单面闭合体不可缝合"被写成"运行时测试实测"但当时无此测试 | **补测试**：`wp_k9_tolerance_occt::occt_refuses_to_sew_single_face_closed_bodies`（sphere/torus → `Err`、六面盒 → `Ok(sealed)`）；`wp_k9_tolerance_auto` 的注释改为引用该测试 |
| 建议 2（小数字） | REPORT `:5` +166→+163；`:98` raw 17→20；`:201` TREE 口径；`:206-207` auto 测试口径 | 全部按实际订正：+163、raw 20 份、TREE 逐日志口径（见 §3.6 上段）、auto 测试**确实在默认套件运行 2 passed**（仅解析套件 0 tests） |
| 建议 3（S5 残留） | §5 结论仍写"不填 0" | 改为"四个计数是结构体必填的 0，`accounting` 说明这些 0 是'不可测'而非'没有缝'" |
| 建议 4 | `proven_red` representative `:280` | 改为 `:285`（与最终树一致） |
| 建议 5（freeze 漂移） | 草案/record 仍挂 `gate-s/baseline-v3` | 改挂 **`gate-s/baseline-v4`（`FREEZE_v4.md`）**，并复核 v4 语义（`export_bytes_gt` 标量、`representation` 读导出字节、未知键 raise、`volume_expect` 标量 + `volume_rel_tol`；v4 未新增 `snapshot_tolerances`） |

本轮全部门禁在**合并了 master 最终态（X1/I8/SLIE）**的树上重跑：fmt / clippy（11 crate 复查）/ 默认 136 二进制
825 passed / 解析 87 二进制 438 passed / K9 定向 7+7+6+6+4+5+2 —— 全绿（`raw/` 各日志首行带 `TREE=dfa4fb7`）。

## 5. 结论

V3 §4.3 的判据 `tolerance_propagates_through_boolean` **通过**，且是"数字对得上"的通过：操作数 `1e-9` / `5e-5`
→ 结果 `5.0001e-5`（`5.000100000000e-5`，`max + 1e-9`），链式 `5.0002e-5`（每操作 +1e-9）累加，值同时写进结果 B-Rep 的存储字段；把规则改成 `min`
或改成"只存不传播"都会让该测试与 Gate-S 草案用例同时变红。容差确实参与判定：同一对盒子在 `1e-3` / `1e-9`
声明下分别得到"容差相对无操作"与"真布尔"，结果体积差 `2 mm³`。

缝合/修复按目标容差吸收并**报四个数**，吸收值取实测残差而非目标值；吸收不下的必须 `warning + not_sealed`；
一条也吸收不了时几何原样返回。诚实边界已在 §4 逐条列出——OCCT 逐实体容差与逐缝记账**没有做到**，
报告里以 `accounting = unavailable` 与 `note` 显式声明：四个计数是结构体必填的 0，`accounting` 说明这些 0 是"不可测"而非"没有缝"，不冒充已实现。

固定项 **6**、消解项 **2**（其一为部分消解）、未覆盖项 **8**。
