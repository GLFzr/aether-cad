# WP-S5 报告 — 拔模角 √2 系统误差（A01）

> 分档口径（V3 §1）：`fixed = 1`（A01 真修好） / `resolved = 1`（A01 修好，无拒绝路径） / `not_covered = 0`。
> 分支 `task/WP-S5`；基线 `0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`；修复提交 `5fc98b32b165e35c4ff6f1d5f3c29137629b0cf9`。

## 1. 做了什么（逐条对应 §4.2 WP-S5 行）

| §4.2 动作 | 落地 |
|---|---|
| 顶点沿对角线内缩 → 改成按面法向内缩 | 新增 `crates/aether-kernel/src/exact_features.rs::inset_polygon_vertex_by_face_normals`：顶面顶点取「两条内偏边线交点」`p - offset·n`（解 `n·out_prev = n·out_next = 1`），每条边/面法向精确内缩 `offset = distance·tan(draft)`。两个 draft 实现（视觉 B-Rep `brep.rs::extrude_polygon_brep`、exact B-Rep `exact_boolean.rs::extrude_polygon_exact`）都改为调用它，否则 exact/STEP 路径仍停在旧角度。 |
| `draft=0` 路径保持 | 函数在 `offset == 0.0` 时原样返回 `p`（位级不变），旧 `bis*0` 与 `p-n*0` 等价；新增 `draft_zero_keeps_the_straight_prism` 钉住 400000 mm³ + 0° 直壁。 |
| evaluator.rs draft 调用处 | **无需改动**：`crates/aether-lang/src/evaluator.rs:553-563` 只把 `draft` 标量透传给 `kernel.extrude_polygon`，缺陷与 √2 都发生在内核顶点内缩。为避免与 WP-S6 冲突，evaluator.rs 一行未动。 |

根因（文件:行号，修复前）：
- `crates/aether-kernel/src/brep.rs:1683-1688`：`bis = normalize(out1)+normalize(out2)`，`top = p - bis*draft_offset`。
- `crates/aether-kernel/src/exact_boolean.rs:3169-3175`：同一份角平分线位移的 exact 副本。
- 数学：角平分线方向位移 `d` ⇒ 相邻面法向内缩量 `d·sin(θ/2)`（90° 角 = `d/√2`）⇒ 实测角 `atan(tan(α)/√2)`。

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `draft_1p5_measured_1p5` 绿（壁角 + 体积双验） | 四壁实测 `1.5°`（最大偏差 `1.42e-14°`，容差 `0.01°`）；体积 `388330.619041937` vs 闭式解 `388330.619041937`（相对误差 `0.0`） | `cargo test -j 1 -p aether-kernel --test wp_s5_draft_angle -- --nocapture` | 通过 |
| 2 | `draft_2_measured_2` 绿 | 四壁实测 `2.0°`（最大偏差 `1.42e-14°`）；体积 `384488.897085696` vs 闭式解 `384488.897085696`（相对误差 `1.514e-16`） | 同上 | 通过 |
| 3 | 两条都有 proven-red（修复前红，实测 1.0607 / 1.414） | 修复前 exit 101；实测 `1.0607813°` / `1.4145008°`（截断即 1.0607 / 1.414），体积相对误差 `8.741e-3` / `1.171e-2` | 见 §3 | 通过 |
| 4 | `cargo test -j 1 -p aether-kernel` 全绿、既有测试一个不少 | `51 → 54 passed, 0 failed`（新增 3 个 WP-S5 用例；原 51 个逐项仍在） | `cargo test -j 1 -p aether-kernel` | 通过 |
| 5 | `cargo test -j 1 -p aether-lang` 全绿 | `11 passed, 0 failed`（与基线一致，evaluator.rs 未改） | `cargo test -j 1 -p aether-lang` | 通过 |

### 2.1 数值对照表（Lead 要求）

| 请求角 | 修复前实测壁角 | 修复后实测壁角 | 修复前体积 / 误差 | 修复后体积 / 误差 | 闭式解体积 |
|---|---|---|---|---|---|
| 1.5° | **1.060781°** = `atan(tan1.5°/√2)` | **1.5°**（±1.4e-14°） | 391724.832653 mm³（+8.741e-3） | 388330.619042 mm³（0.0） | 388330.619042 mm³ |
| 2.0° | **1.414501°** = `atan(tan2°/√2)` | **2.0°**（±1.4e-14°） | 388989.900868 mm³（+1.171e-2） | 384488.897086 mm³（1.514e-16） | 384488.897086 mm³ |
| 0° | 0°（基线已正确，红前即通过） | 0° | 400000.000000 mm³（0.0） | 400000.000000 mm³（0.0） | 400000.000000 mm³ |

闭式解：`d = H·tanα`，`V = H·(W·D − (W+D)·d + 4d²/3)`，`W=100, D=80, H=50`。
壁角量法：`|angle(wall_normal, bottom_normal) − 90°|`（B-Rep `face_metadata`，合同 D7.3 的 handle 内 dense `face_id`）。

### 2.2 proven-red commit

```
$ git log --oneline -2
5fc98b3 fix(kernel): inset draft vertices by face normal so the measured draft angle is exact (WP-S5/A01)
0f8e5cc docs: phase 16 handover (multi-agent playbook + copy-paste prompts) and capability scope ledger
```

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

- 基线 commit：`0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`（0f8e5cc）。复现时**产品代码未改**，只存在新测试文件；原始输出见 `proven_red_output.txt`，结构化记录见 `proven_red.json`。
- 命令：`cargo test -j 1 -p aether-kernel --test wp_s5_draft_angle -- --nocapture` → **exit 101**（`test result: FAILED. 1 passed; 2 failed`）。

```
WP-S5 draft=2 deg:   measured_wall_draft_deg=[1.4145007934175595 x4], volume_mm3=388989.900868151,
                     closed_form_volume=384488.897085696, rel_error=1.171e-2
WP-S5 draft=1.5 deg: measured_wall_draft_deg=[1.0607813409199167 x4], volume_mm3=391724.832653100,
                     closed_form_volume=388330.619041937, rel_error=8.741e-3
thread 'draft_2_measured_2' panicked: wall 0: measured draft 1.414501 deg, requested 2 deg
thread 'draft_1p5_measured_1p5' panicked: wall 0: measured draft 1.060781 deg, requested 1.5 deg
```

- 同一提交、同一用例修复后 → **exit 0**（`3 passed`），见 `after_fix_unit_output.txt`。

## 4. 影响面

改动文件（5 个，均在 Lead 2026-12-05 裁决批准的最小 hunk 内）：

| 文件 | 改动 | 是否越界 |
|---|---|---|
| `crates/aether-kernel/src/exact_features.rs` | 新增 `inset_polygon_vertex_by_face_normals`（+43 行，含文档） | 原 scope 内 |
| `crates/aether-kernel/src/brep.rs` | 仅 `extrude_polygon_brep` 顶点内缩循环（11 行换 9 行）；**未碰任何凸性/其它函数**（WP-S3 区域） | Lead 批准扩范围 |
| `crates/aether-kernel/src/exact_boolean.rs` | 仅 `extrude_polygon_exact` 同一逻辑副本（12 行换 8 行） | Lead 批准扩范围 |
| `crates/aether-kernel/tests/wp_s5_draft_angle.rs` | **新增**双验测试（3 个用例） | 本 WP 新增测试 |
| `crates/aether-kernel/tests/auto_kernel.rs` | 既有 occt-gated 用例 `draft_extrude_never_silently_loses_draft` 的一处期望值 | Lead 批准，见下 |

既有测试期望值变更（唯一一处，Lead 要求逐项写清）：

- **原断言**：`let inset = 50.0 * 1.5_f64.to_radians().tan() / std::f64::consts::SQRT_2;`
  `expected = 50.0 * (8000.0 - 180.0*inset + 4.0*inset*inset/3.0);`
  注释原文：「every corner moves inward by `inset = distance * tan(draft) / sqrt(2)` along each axis」。
- **新断言**：`let inset = 50.0 * 1.5_f64.to_radians().tan();`，`expected` 公式不变。
- **物理依据**：该用例是「体积必须等于闭式解」，而原闭式解把缺陷写成了真值（按角平分线内缩，每条面实际只内缩 `d/√2`，断面为 `(100−2·d/√2·s)×(80−2·d/√2·s)`）。按面法向内缩后断面是 `(100−2ds)×(80−2ds)`，`V = h(A0 − 180d + 4d²/3)`。**容差保持 `1e-9` 未放宽**，断言未删、未注释、未 skip。
- **影响面**：仅此一条用例；修复前它「绿」恰恰是因为它在断言错误值（proven-red 的反面证据）；修复后与 §2.1 同一数值恒等式一致。
- **该用例未在本机执行**（`#![cfg(feature = "occt")]`，需链接 OCCT 预编译库；复跑时本机仅 ~2 GB 空闲且其它 WP 正在构建，按任务书「只跑所需 crate 的默认测试」未启动 OCCT 大构建）。其数值在同一 analytic 内核路径上已被默认特性用例逐位钉住（`HybridGeometryKernel` 体积 = 388330.619041937，相对闭式解误差 0.0 ≪ 1e-9），Lead 的 occt 门禁会覆盖执行。

其它影响面：
- **契约**：未触碰 `crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md`。
- **evaluator.rs**：未改（见 §1）。
- **既有测试**：除上表一处期望值外，零删除/零 skip/零容差变更；kernel 51→54 通过、lang 11→11 通过。
- **Gate-S / W0**：未触碰 `tools/gate_s/**`、`docs/evidence/waves/W0/**`（Gate-S 用例登记归 gate-build；建议 case 断言：`angle(draft extrude)=请求值±0.01°` 且 `volume=闭式解 1e-9`）。
- 提交仅在 `task/WP-S5`（`5fc98b3`），未提交 master。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **occt-gated 既有用例未本地执行**（见 §4）：`crates/aether-kernel/tests/auto_kernel.rs` 需 `--features occt`，本机内存不足未跑。需 Lead 在 occt 门禁里确认 `draft_extrude_never_silently_loses_draft` 绿；若红，唯一可疑点是该用例的 `draft = 0` 分支或 AutoKernel 路由（draft 解析路径未改动）。
2. **非凸/退化多边形**：按面法向偏移在凹角上仍可能自交（旧角平分线实现同样不防护）；`inset_polygon_vertex_by_face_normals` 对零长边/共线邻居回落到旧行为。A01 验收只覆盖矩形/凸角，非凸 draft 属后续能力（未在本轮声明）。
3. **`WP-S3` 共享 `brep.rs`**：我只改了 `extrude_polygon_brep` 的 draft 内缩循环（约 1675-1690 行），未触碰凸性判据（`brep.rs:845` 附近）。合并时两处 hunk 不重叠。
4. **Gate-S 用例文件未写**：`tools/gate_s/**` 属 gate-build 独占写范围，本 WP 未越界创建；如需我补 case JSON 请指定放置路径与 schema。
