# Wave 3 波次报告（WP-18.3 / WP-20.3 / WP-21.1）

> 基线 `master @ 8cbc5bb` → 收口 `master @ 349b830`。三路并发，`aether-kernel` 模块级互斥、`aether-lang` 文件级互斥。

## 1. 交付与双闭环

| WP | 合并 | 审查轨迹 | 判据实测 |
|---|---|---|---|
| WP-18.3 | `fa4f775` | 有条件可信（阻塞 1）→ **可信** `aa61492` | kernel **218 / 218 / 273**（含 `--features occt`）、decompiler 9、contracts 26 |
| WP-20.3 | `c8a7d31` | 可信 `e8be6e0` → 有条件可信（F1–F4）→ 核销 `39fab65` → 核销2 `8eb8c9e` | `aether-lang` **118/118** 双构建 |
| WP-21.1 | `78d0e17` | 有条件可信（B1–B5）→ **可信** `e8ea354` | kernel **226/226** 双构建 |

## 2. 三包各自改变了什么

- **WP-18.3**：TNP `PersistentId` 进契约，参数编辑后顶面/圆角/孔壁**同 id**（`26 bound / 0 lost`），删孔则该名 `lost` 不误绑；空腔由**壳归属**判定（面-边邻接连通分量，外壳 = 包围盒最大分量），无"无法判定"分支；AAG 从 STEP 读真面积/二面角（盒 `4000/4000/5000/5000/8000/8000`，锥台 `296.565051°/243.434949°`）。
- **WP-20.3**：无损重写（未触及区间逐字节不变、`suppress` +1 字节、`unsuppress` 逐字节还原、返回前自解析）；DSL v2 全真求值（`let/if/for/fn/import`、`cache_hits 0→4`、`kernel_calls 4→0`）；**修好三条既有算术谎言**（`2.0in→129032` 应 5080；`in` 编辑得 `19999.96`；裸 `param` 的 `500mm` 被静默夹成 `170mm`）；`RewriteOutcome{validated}` 只增不改。
- **WP-21.1**：DXF 原生 `CIRCLE 2 / ARC 1 / ELLIPSE 5 / SPLINE 4`，几何量可验（ARC `r=5.000000`/扫角 `90.000000°`；ELLIPSE 轴比 `0.577350`=`1/√3` 且换视角跟着变；SPLINE **按规范** 组码 `70/71/72/73=0/3/9/5`、控制点 5）；阶梯剖两平面可证伪（`600 ≠ 900` + 逐点等于各自平面）；局部放大导出文件内自洽（端点最大 `4.000000` vs 半径 `4.0`）。

## 3. 权威门禁

| 门禁 | 结果 |
|---|---|
| `tools/lead_gate/gates.sh W3` | **ALL_GATES=1**；default **1067** / analytic **843** / occt 套件 **621**，全 0 failed |
| 测试名零丢失（Lead 亲自 `comm`） | `MISSING_OCCT=0` / `MISSING_ANALYTIC_178=0` / `MISSING_OCCT_CRATE_63=0` |
| `tools/fsec_gate.sh --full` | **PASS**：`audit --strict` exit 0（P0=0）、fmt CLEAN、clippy CLEAN、**1067 passed / 0 failed** |
| `tools/docs_gate/{update,gen,check}` | PASS；台账 **1014 → 1067**，occt `601→621`、analytic `794→843` |

> 门禁红了 **三次**才转绿。第一次三构建全 101，第二次 default 仍 101。**每次都不是"跑一下就好了"，而是各暴露一个真问题**（见下）。

## 4. 门禁抓到的四个问题（这才是本波最重要的产出）

| # | 现象 | 根因 | 归属 |
|---|---|---|---|
| 1 | NIST STEP 导入 **422** | 空腔探针三射线在"擦边"面 2:1 无解 → **拒绝整个拓扑报告** | WP-18.3，已改壳归属 |
| 2 | SVG 写出 **panic** | Boehm 插入 `k - degree` **usize 下溢**、`knots[j+degree]` 无边界；**普通二次 Bézier `[0,0,0,1,1,1]` 即触发** | WP-21.1，已重写分解 + 修 9 处同类风险 |
| 3 | 圆角测试**单跑绿、多跑红** | `sketch.rs:971` `names.lines.values()` 走 **name-keyed HashMap**，`RandomState` 每实例换种子 → 三角形首顶点随机旋转 → 顶点重编号 → 边 id/BSP 中间体变 | **`20e84ca`（WP-20.2，Wave 2）**，已改按 solver id 有序遍历 |
| 4 | 修好后"恒绿" | 引擎**恒定只上 8/9 条倒角**，而测试期望值 `0.03046` 钉的正是残缺体 | 既有能力缺陷，立 `OPEN-BEVEL-01` |

## 5. 必须写进台账的两条实话

1. **Wave 2 的 `1014 passed` 含运气成分。** 确定性缺陷自 `20e84ca`（Wave 2）起就存在，当时门禁全绿是因为哈希种子序列恰好命中"好分支"（实测基线 6/12 是硬币）。**"恰好绿"不等于"正确"**。
2. **`wp_s9_honesty` 的 `0.03046` 不是跨后端不变量。** analytic 得 `0.03046236`（距中心 2.4e-6），OCCT 得 `0.02840836`（距中心 2.0e-3，**已吃掉 ±5e-3 带宽的 41%**）；两条断言能在同一带宽内同时通过，是两个不同实体的容差巧合。

## 6. 新增跟踪项

| 项 | 内容 | 状态 |
|---|---|---|
| `OPEN-BEVEL-01` | **analytic 后端**第 9 条凸边倒角被 `is_watertight` 拒绝（产品默认 OCCT **9/9 不受影响**）。拒收本身诚实（网格真有 3 条边界三角边）；线索是 **BSP/ear-clip 在镜像侧的数值不对称**——镜像孪生切刀具体积只差第 13 位有效数字，一个 watertight 通过、一个留洞。绊线用例按构建分支断言（occt 9/9、analytic 8/9） | `open`（未排期） |
| `OPEN-AAG-01` | AAG 曲面面积弦近似 **+4.954%**（平面精确）；自适应细分 `AREA_REFINE_MAX_DEPTH=0` 是**打开就错**——depth=6 时同一锥台侧壁变 `369560 mm²`（**+6476%**），因扇形三角形跨 `u=2π↔0` seam 落到对侧参数片 | `open`（未排期） |
| `OPEN-CAVITY-01` | 两后端腔体语义分歧（换依据后成立）：`100×80×50` 内抽 2mm 只开 `+Z` → analytic **5** 面（含腔底 `7296 mm²`）/ OCCT **4** 面；同件通孔孔壁两侧都 `true`（不构成分歧） | 路由 **WP-18.5** |
| Gate-S 两条过时用例 | `WP-K5-M17-occt-owned-iges-refusal` / `-section-refusal` 断言"M17 必拒"，已被 WP-18.2 合法解除 | 路由 **WP-18.5** |
| `OPEN-DSL-01` | `if/for` 读 `@param` 显式拒绝（解析期折叠会固化第一个参数值）；真做需逐语句执行 + 改 `app`/`mcp` 的 features 读取面 | `open`（未排期） |

## 7. 下一波

Wave 4（四路并发，SessionHub 底座落地）：`WP-19.1`（SessionHub + SSE/Ack + `--live`/`ui`）、`WP-21.2`（TNP 尺寸绑定 + GD&T + 图框/BOM）、`WP-22.1`（OCCT 自由曲面 FFI）、`WP-24.1`（CSR 矩阵 + 热分析 + TNP 面载荷）。
