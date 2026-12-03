# Lead 独立结构审查：Phase 15A 计划的五个结构性问题

> **日期**：2026-12-03
> **性质**：Lead 亲自读代码得出的结论，用于与 `PLAN_REVIEW.md`（外部评审）、`PLAN_REVIEW_2.md`（一致性复评）、`CADRUM_API_SURVEY.md`（API 侦察）交叉验证。
> **方法**：`grep`/`read` 静态阅读 + 计数；每条给出可复跑的检查命令。**未运行 cargo**。
> **HEAD**：`880c09f`。

---

## F1（最严重）`AutoKernel` 根本不经过 82 件装配的构建路径

**plan 的假设**（`plan:94-95`）：T7「chassis 6A：3 个代表件迁移到 `AutoKernel`」、T8「其余 30 件迁移」。

**实际**：`crates/aether-app/src/` 里 **`HybridGeometryKernel` 出现 0 次**（`grep -rn HybridGeometryKernel crates/aether-app/src/` 无输出）。三个装配构建器直接调用 kernel 的**自由函数**，返回 `BRepSolid`：

```rust
// crates/aether-app/src/chassis.rs:5-14（porsche911.rs / turbofan_engine.rs 同构）
use aether_kernel::brep::{boolean_brep_fast, make_box_brep, make_cylinder_brep, BRepSolid};
use aether_kernel::exact_boolean::extrude_polygon_exact;
use aether_kernel::exact_features::{revolve_profile_brep, solid_from_exact_brep, translate_brep_solid};
use aether_kernel::hlr_drafting::AnalyticalHlrEngine;
use aether_kernel::mechanical_features::{helix_spring_closed_ground_brep, hex_bolt_threaded_brep, sweep_ybc_tube_brep};
use aether_kernel::step_io::StepPart21Writer;
```

构建器实际使用的 9 个构造入口（计数为出现次数，含注释）：

| 构造入口 | chassis | porsche911 | turbofan | OCCT 对应 |
|---|---|---|---|---|
| `make_box_brep` | 5 | 2 | 2 | `Solid::cube` |
| `make_cylinder_brep` | 31 | 5 | 5 | `Solid::cylinder` |
| `boolean_brep_fast`（经 `k_bool`） | 61 处调用 | 2 | 2 | `Solid::boolean` |
| `extrude_polygon_exact`（**带 draft_deg**） | 7 | 0 | 0 | **无直接对应**（见 F4） |
| `revolve_profile_brep` | 11 | 6 | 15 | `Solid::revolve` |
| `solid_from_exact_brep` | 4 | 0 | 0 | 无（需 `ExactManifoldSolidBRep`→STEP 桥） |
| `sweep_ybc_tube_brep` | 3 | 0 | 2 | `Solid::sweep` |
| `helix_spring_closed_ground_brep` | 3 | 0 | 0 | `Solid::helix` + sweep |
| `hex_bolt_threaded_brep` | 2 | 0 | 2 | sweep/revolve |
| `apply_fillet*` / `apply_shell` | **0** | 1 fillet + 1 chamfer | 0 | `fillet_edges`/`chamfer_edges` |

**后果**：T7/T8 按现写法无法执行——`AutoKernel` 实现的是 `GeometryKernelTrait`，而装配构建器不实现也不消费该 trait。真正要改的是上面 9 个构造入口 + `BRepSolid` 在 app 层的 48 个引用点（`chassis 18 / porsche 11 / turbofan 16 / pose_export 3`）。

**复跑**：`grep -rn "HybridGeometryKernel" crates/aether-app/src/ | wc -l` → 0

---

## F2 三个「致命缺陷」几乎不影响 82 件装配——它们活在 DSL/MCP 路径

**事实**：三个装配构建器里 `apply_shell` = 0 次；`apply_fillet` 只在 `porsche911.rs` 出现一次（`apply_fillet_with_self_healing`，line 1034，制动卡钳），`apply_chamfer_geometry` 一次（line 429）。chassis / turbofan 完全不用圆角与抽壳。

**推论**：
1. 审计认定的「圆角是折面」「抽壳导出写原体」「无惯量」三条，在 82 件装配上**基本不成立为缺陷**（只有 porsche 的 1 个圆角 + 1 个倒角受影响）。
2. 这三条是 **DSL/MCP 用户路径**（`HybridGeometryKernel` + `GeometryKernelTrait`）的缺陷，正是 `capability_boundary_eval.rs` 测出来的东西。
3. 因此 T1–T6（世界 1）交付的才是用户真正抱怨的三条缺陷修复；T7–T9（世界 2）交付的是「7 件 FACETED_BREP 转正 + 导出权威」，与三个致命缺陷无关。

**对 plan 的影响**：计划 Goal 段「用它闭合审计认定的三个致命缺陷」只对世界 1 成立，必须改写；T7–T9 的价值主张要重述（否则 11–13 天在做一件与审计结论只有 7 个 STEP 分类标签关系的事）。

**复跑**：`grep -rc "apply_fillet\|apply_shell\|apply_chamfer" crates/aether-app/src/*.rs`

---

## F3 世界 1 切换到 `AutoKernel` 会撞上三个未分配写域 / 缺失接口

1. **没有 mesh 通道**：`GeometryKernelTrait` **没有**任何网格方法；但 `export_snapshot()` 的返回体 `ConstructiveStepSnapshot` 必须携带 `main_solid_mesh: TessellatedSolidContract` + `faces: Vec<FaceMetadataContract>` + `edges: Vec<EdgeMetadataContract>`（`crates/aether-contracts/src/lib.rs:200-219`）。解析后端靠 `tessellate_brep_solid(&BRepSolid)` 填；OCCT 体没有 `BRepSolid`。plan 全篇未提这件事。
2. **`get_solid()` 是具体类型方法，不是 trait 方法**：全仓 53 处调用（app tests 17 / kernel tests 10 / tessellator 10 / lang 6 / kernel tests 6 / mcp 4）。`AutoKernel` 不能提供 `Arc<StoredSolidState>`（里面装的是 `BRepSolid`）。
3. **`aether-mcp` 持有具体内核**：`crates/aether-mcp/src/tools.rs:47` `pub kernel: HybridGeometryKernel`，line 62 `HarnessGeometryKernel::new()` 构造；`crates/aether-lang/src/rewriter.rs` 8 处、`aether-mcp/src/{section,surfaces}.rs` 3 处在 `#[cfg(test)]` 里直接 new。而 plan 的 T5 写域只有 `crates/aether-kernel/`，T9 写域只有 `crates/aether-app/src/` —— **`aether-mcp` / `aether-lang` 没有任何任务的写域**。

**结论**：世界 1 的迁移需要（a）给 trait 或 `AutoKernel` 增加网格/元数据通道（`cadrum::Solid::mesh` + 面/边元数据转换），（b）把 `aether-mcp`、`aether-lang` 纳入某任务的写域，（c）明确 `export_snapshot` 在 OCCT 后端怎么填。三者 plan 全无。

**复跑**：`grep -rn "pub kernel: HybridGeometryKernel" crates/`；`grep -rn "main_solid_mesh" crates/aether-contracts/src/lib.rs`

---

## F4 `extrude_polygon(draft_deg)` 在 OCCT 上没有直通实现，且 chassis 真的在用

`GeometryKernelTrait::extrude_polygon(..., draft_deg: f64, ...)`（`crates/aether-contracts/src/lib.rs:253`）在解析后端有实现（`crates/aether-kernel/src/brep.rs:1647-1670`，`draft_offset = distance * tan(draft_deg)`；`exact_boolean.rs:3137-3160` 同）。cadrum **没有拔模 API**（`fillet_edges` 只有等半径，无 draft；`Solid` 只有 `extrude`/`loft`/`sweep`/`offset`）。

- chassis 有 **7 处** `extrude_polygon_exact(...)` 调用；必须逐处检查是否传非零 `draft_deg`。
- 可行的替代：`loft(sections, ruled=true)`，把底/顶两个不同尺寸的截面放进去（`plan` 完全没提）。
- 若某些调用传非零 draft 而 OCCT 后端不实现，就是**静默忽略拔模**——与「不得让两套几何成为权威」直接冲突。

**复跑**：`grep -rn "extrude_polygon_exact" crates/aether-app/src/`；`grep -n "draft_deg" crates/aether-app/src/*.rs`

---

## F5「不得放宽既有断言」与「修好缺陷」在数学上互斥，plan 没规定后端归属

既有测试把缺陷当**预期行为**钉住了：

| 测试 | 钉住的是什么 | 换 OCCT 后的结果 |
|---|---|---|
| `crates/aether-app/tests/capability_boundary_eval.rs` | 解析内核的能力边界（含 `arc_steps=2`、圆角偏差、凹圆角静默 no-op、干涉漏检） | 若改跑 OCCT，多个断言会变成相反结论 |
| `crates/aether-kernel/tests/shell_export_honesty.rs` | 抽壳导出必须带抽壳几何（P0-1 回归） | OCCT 抽壳若正确则仍应过，但 `get_solid` 路径不存在了 |
| `crates/aether-app/tests/catia_volume_regression.rs` | `EXPECTED_EXACT_PARTS=75`、`EXPECTED_FACETED_PARTS=7`、`KNOWN_FAILURE_MEASURED_DELTA_PCT=2.5743` | 若装配改走 OCCT，75/7 必然变；若不变，说明装配没改 |
| `crates/aether-app/tests/spec_parameterization_eval.rs` | 参数化漂移 1e-7 | 数值源换了后端就变 |
| `crates/aether-app/tests/fixtures/*.json` | 82 件体积基线 | 同上 |

**plan 从未写明**：`AutoKernel` 是**默认接管**还是**opt-in**（feature / env / 构造处选择）。这一句不写清，「既有 178 全绿」与「圆角从折面变真圆弧」不可能同时成立。

**复跑**：`grep -rn "EXPECTED_FACETED_PARTS\|arc_steps" crates/aether-app/tests/`

---

## F6（小但会直接写错代码）契约 D7 的谓语变体数错了：是 12 个，不是 11 个

`crates/aether-contracts/src/lib.rs:87-118` 的 `SemanticPredicateContract` 有 **12** 个变体：`NormalParallel`、`AxisExtreme`、`WithinSphere`、`SurfaceKind`、`EdgeConvexity`、`EdgeParallel`、`FromFeature`、`AdjacentToFaces`、`AreaRange`、`And`、`Or`、`Not`。

契约 D7 与 `PLAN_REVIEW.md` 都写「11 个谓词变体，OCCT 实现 10 个、`FromFeature` 不支持」。正确表述是「**12** 个变体，OCCT 实现 **11** 个，`FromFeature` 显式 Err」。T4 brief 里「11 谓词的表驱动测试」也要改成 12 / 11。

**复跑**：`sed -n '87,118p' crates/aether-contracts/src/lib.rs | grep -c "^    [A-Z]"` → 12

---

## F7（小）plan 的任务计数与布尔计数不准

- `plan:447` 自称「含 13 个任务 brief」。实际 brief 小节 10 个（T1/T2/T3/T4/T10/T5/T6/T7-T8-T9 合并/T11），任务总表 12 行（含 T0）。三个数对不上。
- `plan:453` 自称「34 union / 27 subtract」。实测 `chassis.rs` 里 `k_bool` 调用 61 处，其中 `BooleanUnion` **33** 次、`BooleanSubtract` **23** 次，其余 5 处为跨行调用/其他 op。数字要用实测值。

**复跑**：`grep -o "k_bool([^;]*" crates/aether-app/src/chassis.rs | grep -o "BooleanUnion\|BooleanSubtract" | sort | uniq -c`

---

## 附：这七条对 plan 的净影响（一句话）

计划的**世界 1 部分（T1–T6）方向对但缺三块拼图**（网格通道 / mcp+lang 写域 / 断言归属）；**世界 2 部分（T7–T9）机制写错**（不经过 `AutoKernel`），且价值被高估（与三个致命缺陷基本无关，只关系 7 个 STEP 分类标签）；**契约 D7 数字错**。T7–T9 的 11–13 天必须先重新决定「世界 2 到底做不做、做到哪一步」，否则整个计划的时间账是虚的。
