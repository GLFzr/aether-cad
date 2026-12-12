# Wave 1 波次报告（WP-18.1 / WP-18.4 / WP-20.1）

> 基线 `master @ 36b5091` → 收口 `master @ 2119188`。三路并发、写域互斥、独立 `CARGO_TARGET_DIR`，零合并冲突。

## 1. 交付与双闭环

| WP | 合并 commit | 独立审查 | 二轮复核 | 判据实测 |
|---|---|---|---|---|
| WP-18.1 | `1279310` | 可信 `1ff136d` | 阻塞核销 `b81aec6` | `aether-kernel-occt` **114 passed / 0 failed**（20 二进制）+ `wp_i8_gear` 5 passed |
| WP-18.4 | `e00604f` | 有条件可信 `f21bc3b` | 可信 `0915f72` | `disc32` **0.22 s**（基线 5.490 s）；kernel 207 / app 218 / `spec_parameterization_eval` 9 passed（82 件） |
| WP-20.1 | `bf3bc38` | 可信 `f02f7fe` | 可信 `ae152cb` | `aether-math` **34 passed / 0 failed**；panic 可达路径 0 |

## 2. 本波最有价值的三条证据（不是"测试绿"，是"证明了什么"）

1. **快路径与慢路径同几何**：`disc32` 提速 24.5× 的手段是放开 O(1) direct-trim 白名单。审查强制同一盘件走 BSP 对照：体积 rel `1.1e-15`、面积 `1.3e-16`、质心 `1.8e-15`；5 个近似边界件（相切/切穿/非平行/阶梯刀/阶梯盘）准入计数**全 0**。提速不是靠少算。
2. **桥在测真几何**：改输入看输出——盒 10×20→12×20 周长 60→64；`r` 5→4 曲率 0.2→0.25；间距 20→24 距离 10→14。把 `BinTools` 载荷忽略，5 条几何用例同时红。
3. **假话被审掉**：WP-18.1 曾声称"法向有但曲率未定义"分支不可达。复审实测该分支可达（`v ∈ (v_max−2.24e-7, v_max)`，四曲率全 `NaN`、`G1`，带宽约 9 个数量级），且真门槛是 `IsTangentUDefined` 的 `|D1|² > theLinTol²`（`1e-7`），其援引的脐点推导差 14 个数量级。状态改判 `resolved` 并补证人。

## 3. 权威门禁

| 门禁 | 结果 |
|---|---|
| `tools/lead_gate/gates.sh W1` | **ALL_GATES=1**；`TEST_DEFAULT_OCCT` 977 / `TEST_ANALYTIC` 763 / `TEST_OCCT_CRATES` 586，三份均 0 failed |
| 测试名零丢失（Lead 亲自 `comm`，非只看脚本） | `MISSING_OCCT=0` / `MISSING_ANALYTIC_178=0` / `MISSING_OCCT_CRATE_63=0` |
| `tools/fsec_gate.sh --full` | **PASS**：`audit --strict` exit 0（P0=0）、fmt CLEAN、clippy CLEAN、**977 passed / 0 failed** |
| `tools/docs_gate/{update,gen,check}` | PASS；数字台账 **926 → 977**，occt/analytic 一并按本波实测刷新为 586 / 763（原为 W8 旧快照 471/644） |

## 4. 剩余风险与已披露边界（不带进下一波当绿灯）

- **ignored 测试 1 条**：`vendor/cadrum/tests/solid.rs:118/131`，第三方 vendored 代码、既有、本波零触碰。不是我们加的 `#[ignore]`。
- **Linux 未实跑**：本机无 Linux OCCT 归档，WP-18.1 跨平台只证明"代码无早退 + 探测生效"，`not_covered` 已路由 `WP-25.1` CI 真跑两条命令。
- **OCCT 只单遍、无 `SetRunParallel`**（WP-18.4 `not_covered`）；阶梯盘/偏心切外缘仍走 BSP。
- **解析路径抽壳是离散的**：`t=2` 管件 `21024.792` vs 闭式 `21111.503`（rel 4.1e-3，内接 40 边形方向正确），该新用例自带 2% 容差并已声明。
- **Gate-S 未跑**：本波不触 Gate-S 仪器；`C-AUDIT-M20-disc32-performance`（阈值 2.0 s，原 FAIL）预期转 PASS，**待 WP-18.5 复跑确认**，不在本波宣布解禁。

## 5. 下一波

Wave 2：`WP-18.2`（M17 七通道打通，含 `aether-contracts` 默认 `Err` trait 方法）+ `WP-20.2`（`.aether` 草图语言修复 + AST Span + `solve_sketch_json`）。两包跨 crate 零交集。
