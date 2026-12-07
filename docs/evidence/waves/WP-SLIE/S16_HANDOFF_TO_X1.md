# S16 case handoff → WP-X1 (`C-AUDIT-S16-fillet-truncate`)

> 作者：impl-slie（WP-SLIE）· 日期 2026-12-07 · 裁决依据：Lead（"S16 不改产品代码；证据整理给 impl-x1"）
> 本文件是给 WP-X1（语料/case_change_record/instrument 权限持有者）的证据与处置建议，不是产品变更。

## 0. 结论

`C-AUDIT-S16-fillet-truncate` 在**产品默认（shipped OCCT）构建上不是产品缺陷**：该 source 的 16 条凸边
全部被倒角、honesty=exact、无任何静默截断。case 的 `degraded: true` 期望只在 analytic 侧有事实基础
（12 条/次的解析 bevel 上限会跳过 4 条孔口圆边），但即便 analytic 侧，Gate-S 的 `check_degraded`
也会因为按 JSON 文档序取**第一个** `degraded` 键而命中 `snapshots[0].representation_honesty.degraded=false`，
把"最终快照已 degraded=true"读成 false。

## 1. 复现与证据（本 WP 分支 `task/WP-SLIE`，commit b0ce24d）

case 源（冻结 `tools/gate_s/cases/c_honesty.json`，`build: analytic`；pilot 语料加 `also_builds:["default"]`）：

```
let b = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> drill_hole(center = [30mm, 40mm, 0mm], diameter = 12mm, depth = 50mm)
    |> drill_hole(center = [70mm, 40mm, 0mm], diameter = 12mm, depth = 50mm)
    |> fillet(target = edges(convex), radius = 2mm);
```

### 1.1 产品默认（OCCT）构建：无截断

- `raw/s16_occt_16convex_edges_scratch.log`（内核级探针，探针源文件仅用于本次调试、已删除、未入库）：
  - `edges(convex)` 在倒角前的 box+2 孔实体上解析出 **16** 条 id `[1..16]`：12 条箱棱（4×100/80/50 mm）
    + 4 条孔口圆边（周长 37.6952 mm，长 37.6952/37.6952/…）。
  - `OcctKernel::apply_fillet(…, radius=2mm)` → **Ok**，`warning = None`，
    `honesty = RepresentationHonesty { representation: ManifoldSolidBrep, degraded: false, … exact }`。
  - 结果体积 388690.266447 → 387772.162847 mm³（Δ = −918.103600，只减材料）。
  - 结果 32 面：`{Plane: 6, Cylinder: 14 (12×r=2 箱棱 blend + 2×r=6 孔壁), Torus: 4 (4 条孔口圆边的
    rolling-ball blend), Sphere: 8 (8 个箱角球面 patch)}` —— 16 条选中边全部有对应 blend 几何。
- `raw/s16_default_fillet_evaluate.json`：产品 `/api/evaluate` 回包 4 snapshots，最后一个 fillet 快照
  `representation_honesty.degraded=false`、`healing_warning=null`、`fillet_checks[0].status="verified"`
  （半径恒等 + 22 组平行对跨距检查通过）。
- Gate-S 该 case 在 default 构建的失败断言只有 `degraded`（observed false，expect true）——这是期望
  与产品实际能力冲突，而不是"截断未报告"。

### 1.2 解析（analytic）构建：确实降级，但被仪器的首匹配读法掩盖

- `raw/s16_analytic_fillet_evaluate.json`：同一 source，最后一个快照
  `representation_honesty.degraded = true`，reason：
  `"analytic fillet fallback: … 5 of 16 selected edge(s) were not filleted (skipped ids: [13, 14, 16, 17])"`。
  （解析 bevel 引擎 `MAX_BEVEL_EDGES_PER_CALL = 12`，孔口圆边不是 planar-planar，被跳过；与 S16 的
  历史截断不同：现在超过 12 条可倒角边是显式 `Err`，而不是 `truncate(12)`。）
- `tools/gate_s/model.py` 的 `check_degraded` 调用 `find_flag(eval_json(last_evaluate(obs)), ["degraded","is_degraded"])`；
  `_walk` 按响应 JSON 的键顺序遍历，`snapshots[0].representation_honesty.degraded=false` 先被命中，
  于是返回 false。产品响应键序：`evaluation` < `snapshots`，故只有把标记放在 `evaluation`（工具结果级）
  才能被该断言看到——analytic 侧产品实际已诚实标记在**最终**快照上。

## 2. 建议处置（WP-X1 决定，任选）

1. **case 限定 analytic + 仪器修正**（推荐）：把 case 的 build 明确为 `analytic`（不加
   `also_builds:["default"]`），并在 `check_degraded` 中改为"优先读最后一个 snapshot 的
   `representation_honesty.degraded`，没有再回退到全文档首匹配"。这样 analytic 侧 LIE→PASS，
   default 侧不再被错误要求降级。需在 `case_change_records/` 记录断言/仪器变更与依据（D-045、D-046）。
2. 保留双构建但把断言改为"**要么**最终快照 degraded=true，**要么** `fillet_checks` 证明全部边已倒角"：
   需要仪器新增条件式断言（现有 35 种原子断言没有该形态），成本更高。
3. 若维持现状，则必须在 X1/X2 报告里把该 case 记为"default 侧期望无效（产品无截断），不参与
   S-lie 硬门"；**不得**把它改判成 pass，也不得为了让 default 通过而让产品制造假降级（Lead 明令）。

## 3. 不要做的事

- 不要为通过该 case 在产品里加"选区 > N 就 degraded/拒绝"的策略：OCCT 构建能完整、精确地完成 16 边，
  人为降级/拒绝是新的谎（违背 GATE_S_SPEC §4 与 Lead 裁决）。
- 不要把 `check_degraded` 改成"只要文档里出现 true 就算 true"（会让"前面步骤降级、最终结果干净"的
  情形误判为最终降级）。
