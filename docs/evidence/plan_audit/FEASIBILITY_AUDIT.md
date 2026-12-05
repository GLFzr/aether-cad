# 《下一轮工作计划》落地可行性审查

> **审查者**：独立技术审查（无历史记忆）。**对象**：`docs/NEXT_ROUND_PLAN.md`（238 行，基准 `9201ab6`，HEAD `e601ff1`）。
> **方法**：只读代码/文档 + 必要时用既有二进制复现；不改产品代码、不 commit。逐条核"根因是否属实 → 修法 → 契约地雷 → 验收可证伪性 → 工期 → 顺序"。
> **口径声明**：工期一律用**计划自身的单位（计划日）**，这样"计划 vs 真实"才是同类比较；另在 §1 给出 Phase 15A 实测的"计划日 → 日历时间"换算，供 Lead 排期。
> **未验证的地方**一律写"未验证 + 需要什么实验"，不做"应该可以"式判断。

---

## 0. 总判定表（18 行）

| # | 任务 | 判定 | 计划工期 | 真实工期（同口径） | 最致命的一条地雷 |
|---|---|---|---|---|---|
| B1 | HTTP/MCP 失败像失败 | **可落地（需修改）** | 0.5–1 | 1–1.5 | 动 `/api/mcp` 的 HTTP 状态码会违反 JSON-RPC-over-HTTP 惯例；`tools/call` 失败**已经**是 JSON-RPC error（`aether-mcp/src/server.rs:86-90`），计划写的动作 3 是伪缺陷 |
| B2 | 几何结果不变量 | **可落地（需修改）** | 2–3 | **4–6** 🔴 | 不变量放错层就修不到默认构建：现有 3 条不变量只在 `aether-kernel-occt/src/features.rs`（`cfg(feature="occt")`），默认构建根本不编译它；且"体积减少量 ≤ 边长×r²"这种上界**挡不住 R40 −52.2%**（见 §2） |
| B3 | 拔模角 √2 | **可落地（照写）** | 1–2 | 1–2 | `probe_draft` 既有断言必须改，属于"修正断言"，要在 PR 里写理由（计划已注意到） |
| B4 | 布尔后凸性标签 | **可落地（需修改）** | 1–2 | **2.5–4** 🔴 | 根因未定死：`brep.rs:845-862` 的凸凹判据依赖"邻接表里先插入的那个多边形的法向与绕向"，而 `brep.rs:482` 的 T-junction 修复会改多边形顶点序列；不先做定位实验就改这段，会撞 241 个测试 |
| B5 | OCCT 真实零件不再崩 | **不可行（改拆 3 项）** | 3–5 | **6–10，且"能建出来"大概率无解** | `EdgeParallel` 的 Err 是**契约 D7.7 明令要求的**（`T15.0b_contract.md:113`"不得返 false"）；计划动作 1 直接违约。469 条边的失败不是"选择器选多了"，是 DSL **无法表达边子集**（`parser.rs:679-751` 无坐标谓词）；验收里的"<15 s"由 B5 的动作**不可能达到**（慢的根因是桥，不是选择器） |
| B6 | STEP 统一 AP242 | **不可行（给替代）** | 1–2 | **3–5（fork cadrum）或 0.5（降级接受 AP214）** | cadrum 0.9.2 的 `write_step` 硬编码 `STEPControl_Writer` 且无 schema 参数（`cadrum-0.9.2/src/occt/io.rs:105-117`、`src/ffi.cpp:2250-2278`）。只改 FILE_SCHEMA = "头 AP242、实体 AP214"，正是计划自己最该避免的静默错误 |
| B7 | 失败点固化负向门禁 | **可落地（照写，排期改）** | 1–2 | **2.5–4** 🔴 | "把每条修复临时回滚确认变红"×≥18 次，每次都要重编译；这是**固定成本**，不是测试写作成本。动作照写，但**不能独立并行**（见 §5 依赖修正） |
| B8 | 多体语义与 STEP 拓扑 | **可落地（需修改）** | 2–4 | **5–8** 🔴 | 已推翻计划的前提假设：s10b 的模型**确实是多体**（12 面/24 边/vol 128000，`raw/matrix_raw.json` 记录 20），所以是**写出器 + 数据模型**双重缺陷（`BRepSolid` 只有扁平 `faces`，`brep.rs:83-95`），不是"模型本来一个 solid"；但"两个 let 只导出最后一个"是**独立语义问题**（`evaluator.rs:118`），与写出器无关 |
| B9 | 参数校验与静默夹取 | **可落地（需修改）** | 1–2 | 2–3 | `thread="M8"` 的动作要给**决策**（实现螺纹 ≈ 不可行 / 显式拒绝），计划写"要么…要么…"不是可执行任务；`pattern` 夹取点已定位（`evaluator.rs:694`），但负尺寸/负体积的入口在 kernel 侧，需逐点列清单 |
| C1 | 质量/惯量/密度出口 | **可落地（照写）** | 1–2 | 1.5–2.5 | 加字段会改 `ConstructiveStepSnapshot` 契约（`contracts/src/lib.rs:232-251`），一批测试用结构体字面量构造快照会编译失败（机械修复，但要一次列全） |
| C2 | 装配入口 + BOM + 干涉 | **可落地（需修改）** | 4–6 | **9–15** 🔴 | 这是**语言层**新表面（`part()/mate()` 要过 lexer/parser/AST/evaluator/导出），不是接线；且 BOM 要"质量"→ 依赖 C1，计划把 C1/C2 排成并行 |
| C3 | 2D 工程图最小闭环 | **可落地（需修改）** | 5–8 | **10–16** 🔴 | "从 3D 约束映射 2D 尺寸"的**源只有两个**：`@param`（`ast.rs:24-25`）与草图约束（`ast.rs:48-52`）；特征参数（`box(dx=100)`）没有 2D 实体可挂靠，所以"尺寸值与 3D 一致(1e-6)"只能对"有投影可挂靠"的那部分成立，必须先定义范围 |
| C4 | STEP 导入入口 | **可落地（照写）** | 2–3 | 2.5–4 | 验收"用自己导出的做双向测试"会踩 D9：OCCT 写出的 AP214 被解析 parser 读成**静默空实体**（`T15.0b_contract.md:125`），必须让 `read_step` 按 D16#20 回落到 OCCT，且测试断言必须看 volume>0 |
| C5 | OCCT 模式恢复解析通道 | **欠定义** | 2–3 | 3–5 | 只读访问器**只能救"历史全程解析"的句柄**：HTC180 这类零件第一个退化布尔后就再无解析体，访问器返回 None → 501 照旧。验收里"带尺寸 2D 视图"还依赖 C3 |
| D1 | 拓扑命名 TNP | **可落地（需修改）** | 10–15 | **15–25** 🔴 | 现状 id 是 `TopoShape` 裸堆地址（`T15.0b_contract.md:107-109`），**没有任何持久身份**；这不是"加一层"，而是在 6 万行内核上补一套命名+重匹配+选择器重绑（还要 82 件回归） |
| D2 | 公差 / GD&T | **欠定义** | 8–12 | 9–14 | DSL 已经能解析 `@param ±`（`parser.rs:198-199`），PMI 写出器也有（`step_io.rs:463-501`），但 `pmi_annotations` 全仓恒空（`exact_brep.rs:875` + 4 处 `vec![]`）。真正的工作是"定义公差语义"，计划没定 |
| D3 | 性能与规模 | **可落地（需修改）** | 5–8 | 7–12 | 计划的"`/api/evaluate` 24 MB 响应"**已有开关**（`server.rs:57` `include_mesh` 默认 true，`:77-83` 有轻量路径）；48 孔 17 s 的根因是"每孔一次布尔"（`evaluator.rs:701-716`），修法是 N 元布尔/批量切割——这是新内核能力，不是调优 |
| D4 | CI/可移植 | **不可行（本机）** | 2–3 | 本机 0.5–1 + **外部阻塞** | "在 ubuntu 实跑 CI"需要 push 到远端 runner；本仓**无 remote**（`PHASE15A_WORK_ARCHIVE.md:244` §8#2 已登记）。计划把它当 2–3 天本地任务，性质就错了 |

**合计**：计划 **53–83 计划日**（§2 表口径），真实 **84–137**，约 **1.6×** 低估；低估集中在 B5/B6/B8/C2/C3/D1。
**判定分布（18 条，合计已核对）**：可落地（照写）**4** = B3、B7、C1、C4；可落地（需修改）**9** = B1、B2、B4、B8、B9、C2、C3、D1、D3；不可行（给替代）**3** = B5、B6、D4；欠定义 **2** = C5、D2。

### 0.1 三条结论

**① 能不能按现计划开工？**
**能开工，但不能按 §6 的波次全速开工。** 可以立刻开工的是 B1、B3、B9、C4（4 条，动作具体、根因已核实、不碰契约）。B2 与 B4 必须**改成 B4 先、B2 后**（现计划波次①把它们并列，但 B2 的"全凸才启用体积不变量"依赖 B4 的凸凹标签正确性，并列会让 B2 误杀合法圆角——这正是 Phase 15A T3b 已经踩过一次的坑）。B5/B6/D4 按现写法**不能开工**。

**② 必须先改定义才能开工的 3 个任务**
1. **B5**：拆成三个可验收的小项（选择器语义 / DSL 局部选择 + 可行性预检 / 可中止与诊断），删掉"能建出来"和"<15 s"。
2. **B6**：先做**决策**（接受 AP214 并写进交付口径 / 或批准 fork cadrum 的 spike），否则 1–2 天写出来的一定是假 AP242。
3. **B8**：把"多体语义（`part()`）"从 B8 拆出，B8 只保留"写出器按连通分量为每个体写一个 shell / 或显式拒绝"，因为语言层改动比写出器大 3 倍以上。

**③ 整个计划最可能失败的地方**
**不是任何一个技术点，而是"诚实"与"能力"的取舍没有被显式承认。** 15B 的完成定义 ① 是"所有错结果变成显式错误"——这在技术上**很容易达成**（拒绝即可），代价是默认构建的圆角/倒角/放样/实心回转在大量件上变成不可用；于是"15B 完成 = 可被信任地试用"会在用户侧变成"能用的更少了"。计划没有写这条取舍，导致 15B 的"完成"看起来是能力提升、实际是能力收缩 + 门禁。**如果不在开工前把 15B 的完成口径改成"可证明的诚实（拒绝 + 记录 + 负向门禁），不承诺能力"**，15B 结束时会出现"全部指标达成、但没人愿意用"的结果。

---

## 1. 工期口径与 Phase 15A 实测定标（§5 问题 5 的公共依据）

Phase 15A 的实际数据（`git log 8cb8fc7..59d44fa`）：
- 计划估时：**串行 20–29 天 / 关键路径 15–20 天**（`docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md:115`）。
- 实际：**2026-12-04 22:16 → 12-05 15:57，约 18 小时墙钟**；15 个任务 + 15 份独立审查 + 62 提交 + **+24,508 行 / 77 文件**（`PHASE15A_WORK_ARCHIVE.md:19-24,183-184`）。
- 单个任务墙钟：T1 24 min、T5（838 行 + 780 行测试 + 20 行路由矩阵）44 min、T2m 60 min。

**换算**：15A 的"计划日"≈ **1.2–1.6 计划日 / 墙钟小时**（15–20 计划日 ÷ 18 h）。所以：
- 本审查的"真实工期"一律用**计划日**（与计划同单位，可直接替换计划里的数字）；
- 若要排日历时间：**84–137 计划日 ≈ 60–100 墙钟小时 ≈ 8–13 个连续工作日**（沿用 15A 的 Lead+子代理+独立审查流程；若单代理串行无并行审查，乘以 1.5–2）。

**这个换算说明一件事**：计划的总量级（53–83 天）**在 15A 的同一单位下并不过分**；真正的问题是**分布**——有 6 条任务的难度被低估到 1.5–2×，而其中 B5 的失败模式是"再多时间也可能无解"，这不能用工期数字吸收。

---

## 2. Phase 15B 逐条

### B1 让 HTTP/MCP 的失败"看起来像失败"（计划 0.5–1 天）

1. **根因属实吗？属实（两处，且有第三处是伪缺陷）**
   - `crates/aether-app/src/server.rs:184-253`：`/api/export/*` 一律 `(200, ct, data)`；只在 `#[cfg(feature="occt")]`（`:232-252`）把空载荷转 501。默认构建下 igs/dxf 空载荷 = **200 + 0 字节**。
   - `server.rs:39-97`：`/api/evaluate` 结尾固定 `(200, ...)`（`:96`），且 body 里的 `snapshots` 取自 `srv.state.snapshots`（`:91`）——求值失败时返回的是**上一次的旧的**快照，无 `stale` 标记。
   - **伪缺陷**：计划动作 3 说"`/api/mcp` 的 `tools/call` 失败 → JSON-RPC `error`，不用 `result` 里塞 `supported:false`"。代码**已经是** JSON-RPC error（`crates/aether-mcp/src/server.rs:86-90`，code −32000）；`supported:false` 是"能力不支持"的**成功结果**（语义正确）。真正的问题是 `server.rs:255-265` 给 `/api/mcp` 永远回 200——但那是 JSON-RPC-over-HTTP 的惯例，不该改成 5xx。
2. **修法可行吗？** B1 的动作 1/2 可行且正确。动作 3 应改成"保证 `/api/mcp` 的 body 里 `error` 或 `result.isError` 二选一非空，并把 `supported:false` 与失败在文档里区分"。另需补一条计划没写的：**失败时 `/api/export/*` 必须拒绝导出旧快照**（现在失败后旧快照仍可导出，这是 deep_test N1 的 22 组证据），这属于"清空或 stale 标记"的同一处修复。
3. **隐藏地雷**：现有 smoke 测试断言导出 **200**（如 `server.rs:488-500` 的 evaluate 200、`occt_mcp_smoke` 的导出断言）。把 200 改 4xx 会让一批既有断言变红——这与"既有 178 全绿"约束**冲突**，必须在任务里显式列出"这批断言按新语义修正"，否则执行者会为了保绿而放宽（违反约束 3）。
4. **验收可证伪吗？** 计划三条负向测试**可执行**，但需补名字与断言：`export_empty_payload_is_not_2xx`（断言 `status>=400` 且 body 含 `error`）、`failed_evaluate_returns_5xx_and_no_stale_snapshots`（断言 `snapshots.is_empty() || snapshots[i].stale==true`，并断言 export 随后返回 ≥400）、`igs_empty_is_501_also_in_default_build`。空洞的是计划里的"既有 178 全绿"——它没说清"哪些既有断言要按新语义改"，改成"受影响断言清单 + 逐条理由"。
5. **工期**：1–1.5 计划日（改 3 个端点 + 清旧快照 + 修 5–8 处既有断言 + 3 条负向）。计划 0.5–1 略低（×1.5，边界红）。
6. **依赖/顺序**：无前置，可在波次①。
7. **判定**：**可落地（需修改）**——删动作 3 的错误主张，补"旧快照拒绝导出"和"受影响断言清单"。

### B2 几何结果不变量全覆盖（计划 2–3 天）

1. **根因属实吗？属实，但只说了一半。** 现有 3 条不变量（体积不得增大 / bbox 不得超出 / 水密不得退化）在 `crates/aether-kernel-occt/src/features.rs:54-57,71-160`（`ensure_feature_result_is_valid` + `selection_is_all_convex`），**整个 crate 由 `cfg(feature="occt")` 守护**。默认构建（解析内核）里 **没有任何结果不变量**：`crates/aether-kernel/src/healing.rs:25-45` 只做半径二分降级、`:70-71` 对倒角**静默夹紧**（`min(max_safe*0.95)`）。所以"R40 圆角 −52.2% 无警告"（EXAM_RESULT §2.2、LEAD_PROBES）属实，根因 = **不变量只存在于 OCCT 后端**。
2. **修法可行吗？动作可行、**上界判定方法不可行**。**
   - 计划写"体积减少量必须落在一个几何上界内（例如 ≤ 该边长×r² 量级）"。实测反算：100×80×50 盒、12 条棱、R40，**正确圆角根本不存在**（r 超过相邻面跨度），而 `L_total·r²` ≈ 920×1600 ≈ 1.47e6 ≫ 实际切除 2.09e5——**这个上界挡不住 R40**。同理"深_test 所有错结果都变成 Err"里，圆弧棱边 chamfer 是**算法算错**（SSI 近似），不是"越界"，靠量值上界也抓不到。
   - 正确的三条替代：**(a) 前置可行性**（r ≤ 相邻面最小跨度×安全系数，解析侧已有 `healing.rs:75` 的 `estimate_max_safe_fillet_radius`，把它从"降级用"改为"拒绝用"）；**(b) 单调性 + 定号**（全凸选择：体积必须严格减小、bbox 不得增长、水密不得退化——把 OCCT 侧三条**上移**到共用层）；**(c) 闭式解对照**（只对可闭式求解的规范件：盒/柱/板+孔，断言相对误差 ≤1e-6，而不是"上界"）。
3. **隐藏地雷（两条，都是硬的）**
   - **层选错 = 白修**：若把不变量放 `AutoKernel`（`crates/aether-kernel/src/auto_kernel.rs`），默认构建**不编译该类型**（契约 D14），R40 依旧静默。必须放 **`aether-lang` 求值器**（`evaluator.rs:82-105`，这里同时拿得到 `volume_before/after` 与选择器）或 `HybridGeometryKernel` 的包装层。
   - **误杀风险已被证明**：Phase 15A T3b 的"体积必须减少"无条件套用，把合法**凹圆角**（`target=edges(concave)`，解析后端诚实地加料 `gain=42.92`）判成 Err（`PHASE15_HANDOVER.md:932`、`PHASE15A_WORK_ARCHIVE.md:110`）。计划的"凸边/凹边分开"方向对，但**前提是凸凹标签正确**——而这正是 B4 的缺陷（6/12 棱标反）。**因此 B2 必须在 B4 之后**，且必须复用 B4 修好后的同一套凸凹来源，不能各写一套。
4. **验收可证伪吗？** 计划三条：`R40` 变 Err（可证伪 ✓）、deep_test 全部"错结果"变 Err（**部分不可证伪**：没给清单）、合法特征不受影响（**空洞**）。替代写法：
   - `r40_fillet_on_100x80x50_is_refused`（断言 `Err` 且错误文本含 `radius` 与 `span`）；
   - `convex_chamfer_never_adds_material`（带孔板倒 2 mm，断言 `dV ≤ 0`；这是 deep_test N3 的 +54.79 反例）；
   - `box_with_hole_fillet_r3_keeps_closed_form_volume`（±1e-3，来源：Minkowski 闭式解 393,181.662 已在 EXAM §2.2 复核）；
   - `concave_fillet_still_adds_material`（Phase 15A 既有 `concave_fillet_adds_material_and_is_not_rejected` 必须仍绿）；
   - 逐案例清单化：deep_test N3/N4/N6 的 6 个案例各写一条，**点名断言**，不许写"全部"。
5. **工期**：4–6 计划日（层迁移 1–2、5 类不变量 1–2、闭式解测试 1、全量回归 + 修误杀 1–2）。计划 2–3 → **×2 低估，标红**。
6. **依赖/顺序**：**B4 → B2**（凸凹标签）；B2 的"空布尔 → Err"与 B8 动作 3、B1 的动作 1 三者重复，**只能在 B2 里实现一次**，B1/B8 引用。
7. **判定**：**可落地（需修改）**——改上界法为"前置可行性 + 单调性 + 闭式解"，明确层 = 求值器层，依赖改 B4 先行。

### B3 拔模角修正（计划 1–2 天）

1. **根因属实。** `crates/aether-kernel/src/brep.rs:1670`：`let draft_offset = distance * draft_deg.to_radians().tan();`，`:1688` 把该 offset 沿**顶点角平分线** `bis` 位移。矩形角平分线与面法向夹角 45°，实际面内收 `offset·cos45°` → 实测 `atan(tan(1.5°)·cos45°)=1.0608°`，与 EXAM §2.2(c)、deep_test"命令 2° 实测 1.414°"一致（全局 √2 偏差，属实）。
2. **修法可行吗？** 可行，且是唯一正确改法：按**每个面**的法向内缩 `h·tan(draft)`，顶点位置由相邻两面在新位置的**交线**解出（矩形角点 = 两条偏移线的交点，等价于 Minkowski/斜接）。比直线插值复杂一点，但对矩形/多边形截面都精确；`draft=0` 路径天然保留。
3. **隐藏地雷**：① 拔模体现在**解析 STEP 的解析面**上，改几何会改体积 → 触碰 `probe_draft`、`spec_parameterization_eval`、`catia_volume_regression`（75/7）等钉死数字的既有断言；② 非凸/凹多边形截面的"面法向内缩"会导致自交（需要前置检查，或只保证凸截面精确）；③ OCCT 侧无 draft（契约 D8 返回 Err），所以"两种构建一致"不可能，验收只能对默认构建。
4. **验收可证伪吗？** 计划的两条可执行：`extrude(draft=1.5°)` 壁角 = 1.5°±0.01°（来源：剖切轮廓斜率，`section_diag.py` 同法）、体积 = 闭式解。但"闭式解"必须写清公式（`a_eff = tan(draft)` 的真值链），否则执行者会拿 kernel 自己的数当标准答案。补：`non_rectangular_section_draft_matches_per_face_offset`（六边形截面对边距 = 2·h·tan）。
5. **工期**：1–2 计划日。与 15A 的 T3b（同类量值修正 + 护栏）规模相当，**合理**。
6. **依赖/顺序**：独立，可波次①。**注意**：B3 修完，"拔模不足被 DFM 放过"的观感会变化（1.06→1.5），但 DFM 阈值仍是 1.0°，属 C/D 阶段，不影响。
7. **判定**：**可落地（照写）**。

### B4 布尔后凸性标签错误（计划 1–2 天）

1. **根因属实吗？现象属实，根因未定死（这是本条最大的问题）。** 凸凹判据在 `crates/aether-kernel/src/brep.rs:850-864`：
   ```
   let b1_inward = n1.cross(&t);
   let dihedral_deg = if n2.dot(&b1_inward) < 0.0 { 180.0 + bend } else { 180.0 - bend };
   ```
   该式仅在"邻接表里 `adj[0]` 所属多边形的绕向与其 `p.normal` 一致、且 `distinct_faces[0]` 确为 f1"时成立。邻接表在 `brep.rs:750-757` 按 `(min,max)` 顶点对建，存入的是**每个多边形自己的 `p.normal`** 与**它自己的有向边 (a,b)**；而 `brep.rs:482 build_brep_solid_from_polys` 的 T-junction 修复（`:499-561`，5 mm 体素格）会**改写多边形的顶点序列**。布尔之后面片集合重排，`adj[0]` 可能是另一个面、绕向也可能与面法向不一致 → 符号翻转 → 凸凹翻转。**这是可验证的假设，不是结论**；必须在开工第一件事做定位实验（见 §7 未验证清单 #1）。
2. **修法可行吗？** 两条路都可行，优先第二条：
   - (a) 规范化：判据改用**面的法向**（`BRepFace.normal`，`brep.rs:764` 由 `normal_acc` 求得）+ 把 `t` 规范到"与面法向成右手系"的确定方向；
   - (b) 换判据：用与 OCCT 侧一致的**双探针法**（`aether-kernel-occt/src/selector.rs` 的 `EdgeConvexity` 双 `contains` 探针，Phase 15A T4 已用 1439 个角度扫描验证），在解析侧用 BSP 实体做内外判定。比 (a) 慢但语义与 OCCT 一致，可跨后端对齐（对 B2/C5 都有利）。
3. **隐藏地雷**：`convexity` 是选择器（`crates/aether-kernel/src/selector.rs:145-200` `eval_edge_pred`）、DFM（`aether-assembly/src/dfm.rs`）、STEP 元数据三处的输入；改判据会同时改 `edges(convex)` 的选中集合 → 所有用 `edges(convex)` 的既有测试与 82 件工程。**必须先在 82 件上做前后对照**（选边数、凸凹分布），而不是只看 box+hole。
4. **验收可证伪吗？** 计划"`box+hole` 的 `edges(convex)` 选中数 = 12"**可证伪 ✓**（且 12 是闭式：盒 12 棱 + 孔的两圈圆棱在 `EdgeConvexity(Convex)` 下如何计数要写清——A 处孔口圆棱也是凸棱！所以**正确期望值不是 12**：盒 12 条 + 孔口 2 圈圆弧（若解析化）= 14 条；deep_test 说"12 条外凸棱里 6 条错"，需先定义"外凸棱"口径）。替代写法：`box_with_through_hole_convex_edge_count_matches_expectation(14)` 并在测试注释里给出计数口径；`dfm_box_with_hole_has_no_false_overcut`。
5. **工期**：2.5–4 计划日（定位实验 0.5–1、改判据 1、82 件对照 + 修回归 1–2）。计划 1–2 → **×2 低估，标红**。
6. **依赖/顺序**：**B4 必须先于 B2**（B2 的"全凸"前提）；B4 与 B5 的选择器语义共用 `EdgeConvexity`，B5 修完后要复跑 B4 的对照。
7. **判定**：**可落地（需修改）**——把"直接改符号"改成"先定位（三组受控实验）再定判据"，并把期望值口径写死。

### B5 OCCT 真实零件不再崩（计划 3–5 天，最重）

1. **根因属实吗？三条根因，计划只对了一条。**
   - **(a) `EdgeParallel` 报错**：属实，但**是我们自己的代码按契约故意报的**。`crates/aether-kernel-occt/src/selector.rs:818-830`（`straight_edge_direction`）对闭合/退化边返回 `Err("… closed or degenerate … (contract D7.7)")`；契约原文 `T15.0b_contract.md:113`：**"`EdgeParallel` 对圆弧边…返 `Err`，不得返 `false`（会被当成'确定不平行'）"**。所以计划动作 1"返回不选中而不是整查询 Err"**直接违反 D7.7**，必须先写契约勘误（Phase 15A 有 7 条勘误先例，`T15.0b_contract.md` 可出 v3）。
   - **(b) 469 条边圆角失败**：**不是"选择器选多了"**。证据链：`docs/evidence/independent_audit/models/htc180_base.aether:105-106` 的模型是 `fillet(target = edges(convex && parallel(+Z)), r=6)` 与 `fillet(target = edges(concave), r=0.8)`；DSL 的选择器表面（`crates/aether-lang/src/parser.rs:679-751`）只有 `convex/concave/smooth/cylinder/plane/normal/parallel/axis_max/axis_min/from_feature/adjacent_to`——**没有坐标/球域/面积任何"局部化"谓词**。所以 `edges(concave)` 只能是**全零件所有凹边**（该零件 40+ 孔、4 BOSS、3 筋、密封槽，469 条量级合理），其中密封槽/薄壁处 R0.8 装不下 → OCCT 一次性 MakeFillet 全部失败并聚合报错（`EXAM_RESULT.md:457`）。**真正的根因是"DSL 无法表达要倒哪 8 条"，不是选择器算多了。**
   - **(c) 83–177 s + 0 快照**：`0 快照` 是 B1 的行为（求值 Err → 整份评估中止，`evaluator.rs` 逐 pipeline `?` 传播），不是 B5 的崩溃；`83 s` 的根因是**第一次退化布尔之后整件转 OCCT 拥有**，此后每次布尔都要"解析→STEP→OCCT"过桥（`auto_kernel.rs:306-335` `boolean_both_analytic` + `:270-278` `bridge_to_occt`），实测逐步骤线性涨到 8.4 s/步（`EXAM_RESULT.md:367`）。
2. **修法可行吗？分三块，两块可行、一块不可行。**
   - (a) 可行但**必须走勘误**：把 `straight_edge_direction` 拆成"非直线 ⇒ `Ok(false)`（圆弧边永远不可能是'平行于轴的直线'，与解析后端 `crates/aether-kernel/src/selector.rs:155-160` 用边切线的行为一致）"与"零长度/退化 ⇒ 仍 `Err`"。这样既不违反 D7.7 的**本意**（防"无法判定就说不平行"），也不制造静默错，还消除两后端语义分裂（D16 的前提）。**1–2 天 + 6 条测试。**
   - (b) 可行且**比计划便宜**：先在 DSL/解析器暴露契约里**已经存在**的 `WithinSphere`（`aether-contracts` 变体存在，OCCT 侧已实现 `selector.rs:717` `within_sphere`），让用户能写 `edges(concave && within_sphere([x,y,z], 12))` 选中局部 8 条；再加 **OCCT 侧可行性预检**（把解析侧 `healing.rs:75 estimate_max_safe_fillet_radius` 的"相邻面跨度"逻辑移到 OCCT 侧，逐边预检，超限边先剔除并**列出边号 + 建议半径**）。**2–3 天。**
   - (c) **不可行**："单次特征超阈值可中止" 可做（0.5–1 天，但要传取消标志穿过 20 个 trait 方法 → 实际是接口污染，建议改为"OCCT 侧按 wall-clock 预算 + `BRepFilletAPI` 前预检减边"）；**"整件 <15 s" 做不到**——它需要消除退化原因（解析布尔保 exact_brep）或消除桥，两者都不在 B5 动作内。**这是验收标准写错了，不是工期问题。**
3. **隐藏地雷**：① D7.7 违约（(a)）；② `EdgeConvexity` 的"1 邻面边 = SmoothTangent"是 Phase 15A 勘误 #7（`PHASE15_A_WORK_ARCHIVE.md:98`），修 `EdgeParallel` 时容易顺手把 `<2` 邻面也放宽成 false，会重新毒死选择器；③ (b) 的 `WithinSphere` 在 OCCT 侧对**边中点**判定（`edge_midpoint`），与解析侧用 `edge.midpoint` 一致——但桥接体上缝边中点可能偏，需断言两后端选中数相同；④ 修完 (a) 后 `edges(convex && parallel(+Z))` 在带孔件上会**重新选中**孔口圆棱（解析侧行为），法向/圆角语义会变，必须跑 82 件对照。
4. **验收可证伪吗？** 计划两条都不可执行："能建出来（或明确报错）+ <15 s"——"建出来"与"报错"两个互斥结果都算过，等于没有验收。替代（三条，各自可断言）：
   - `edge_parallel_on_full_circle_matches_analytic_backend`（同一 box+hole，两后端 `edges(convex && parallel(+Z))` 选中数相等，且解析侧该数为**已知常数**）；
   - `degenerate_edge_still_returns_err`（负向：零长度边仍 Err，防"全 false"化）；
   - `within_sphere_narrows_concave_fillet_to_expected_edges`（HTC180 下壳，断言选中 8 条、OCCT 圆角成功、体积与"局部闭式解"差 ≤1e-3）；
   - `occt_fillet_failure_lists_edges_and_suggests_radius`（构造一个必然失败的用例，断言错误文本含边数与该件最小可行半径）。
5. **工期**：6–10 计划日（a 1–2、b 2–3、诊断/预检 1–2、82 件与既有 occt 188 测试回归 2–3）。计划 3–5 → **×2 低估，且"能建出来"目标不可承诺**。
6. **依赖/顺序**：B4 之后（共用 `EdgeConvexity`）；B5 不与 B8 并行（都会动"实体是多体/单体的假设"）；`within_sphere` 的 DSL 暴露需同步 `aether-contracts` 与解析侧（解析侧 `eval_edge_pred` 已实现 `WithinSphere`，`selector.rs:161`，只差 parser）。
7. **判定**：**不可行（给替代方案）**——按上面三小项拆成 3 个任务，删掉"能建出来"与"<15 s"。
8. **概率判断（本条最需要的数字）**：`P(EdgeParallel 语义修好且两后端一致)=0.9`；`P(给出可操作诊断+建议半径)=0.8`；`P(HTC180 下壳在本轮范围内"能建出来")=0.15–0.25`；`P(整件 <15 s)=0.10–0.15`；**`P(按计划原验收全达标)=0.10–0.15`**；按本审查拆成三小项后 `P(可交付"诚实诊断 + 局部圆角可用")=0.80–0.90`。**这是整个计划里唯一"再多时间也不保证能修"的任务**，所以它必须最先被重定义。

### B6 STEP 交换统一 AP242（计划 1–2 天）

1. **根因属实。** 解析写出器是 AP242（`crates/aether-kernel/src/step_io.rs:18` `new(use_ap242_pmi: bool)`、`:463`）；OCCT 写出器注释直接写 "text STEP (AP214)"（`crates/aether-kernel-occt/src/io.rs:1-16`、`:30-31`），其底层 cadrum `Solid::write_step` 走 `STEPControl_Writer` 且**没有任何 schema 设置**（`~/.cargo/registry/.../cadrum-0.9.2/src/occt/io.rs:105-117`、`src/ffi.cpp:2250-2278`）。实测 `[occt]` 下壳 STEP schema = AP214（`EXAM_RESULT.md:295`）。
2. **修法可行吗？计划的两个选项一个不存在、一个危险。**
   - "OCCT 写出也走 AP242"**不存在**：cadrum 0.9.2 的 Rust API 无 schema 参数，必须改 `ffi.cpp` 并本地 fork/vendor cadrum（`Interface_Static::SetCVal("write.step.schema","AP242DIS")` 或在 Transfer 前设 writer 参数）。fork 的代价不是 1 天：改依赖来源（`=0.9.2` → path patch）、重建 C++（本机能编，契约 D13 证明 `cc` 可定位 MSVC）、双平台（CI 的 Linux 资产按 **cadrum release** 下载，fork 会失配）、再用两套构建跑导出往返门（T6），**3–5 天**。
   - "用解析 writer 重写头"**危险且不可行**：解析 writer 只接受 `ExactManifoldSolidBRep`/`BRepSolid`（`step_io.rs:550-566`），无法接受 OCCT 句柄；而"只改 FILE_SCHEMA 字符串"会得到 **头 AP242 + 实体 AP214** 的文件——这正是计划自己定义的"静默错误"（读者在严格校验下拒绝，宽松读者按 AP214 解释，PMI/语义全丢）。
3. **隐藏地雷**：① 验收"用外部工具（或第二套 parser）能读回"——**不能用本仓 `step_parser`**：契约 D9 实测 OCCT 写出的 STEP 被解析 parser 读成 `volume=0, faces=0` 的**静默空实体**（`T15.0b_contract.md:125`），用它做读回校验等于用坏掉的尺子量；必须用 cadrum `read_step` 或外部工具（本机无外部 CAD，需注明）。② AP242 的真需求是 PMI/语义（D2 的产出），若 D2 不做，"统一 AP242"只是换字符串，**零用户价值**。
4. **验收可证伪吗？** 计划"schema 都是 AP242"可证伪，但**如果修法只能改头，它会把假的变成真的通过**。替代写法（按决策分支）：
   - 决策 A（推荐）：`occt_step_schema_is_documented_ap214`（断言导出文本 `FILE_SCHEMA(('AP214…` 且文档/交付口径写明"OCCT 路径为 AP214；AP242 仅解析路径"）+ `write_step_schema_is_reported_in_bundle`（导出 bundle 里带 `schema` 字段，调用方可判）；
   - 决策 B（fork）：`both_backends_export_ap242_with_valid_entities`（断言 schema = AP242 **且** cadrum `read_step` 回读体积一致，且 AP242 文件里出现 `ADVANCED_FACE` 而非仅 `FACE_SURFACE`）。
5. **工期**：决策 A 0.5 计划日；决策 B 3–5 计划日。计划 1–2 → **只有走 fork 才需要 3–5，走 A 则计划严重高估**（性质不同，必须选）。
6. **依赖/顺序**：B6 若选 B，则必须在 C4 之前（导入回读要能读 OCCT STEP）且与 D2 排序（PMI 是 AP242 的唯一实质收益）。现计划把 B6 放在 C4 前是对的，但没写这个依赖理由。
7. **判定**：**不可行（给替代方案）**——先做决策，不要写成"1–2 天统一 AP242"。

### B7 把失败点固化成负向门禁（计划 1–2 天，与 B1–B6 并行收尾）

1. **根因属实吗？** 不涉及根因，是对"门禁纪律"的补强，方向正确且与 15A 的经验一致（15A 有一条 `the_gate_would_have_caught_the_un_shelled_export`，`PHASE15A_WORK_ARCHIVE.md:139`）。
2. **修法可行吗？** 可行，但**成本结构被低估**：写 18 条测试是 1 天；"把每条修复临时回滚确认对应测试变红"是 **18 次改代码 + 重编译 + 重跑**（`cargo test -j 1` 全量 241 条在本机约 100 s，加上编译每次 1–3 min）→ 固定成本 1.5–3 天。15A 的 6 份审查做过同样的破坏性验证，那是**审查者**的时间，不是实现者的。
3. **隐藏地雷**：① 负向测试若依赖"修好之前会失败"，而修复尚未合并，测试必须先红——意味着 **B7 不能与 B1–B6 并行**（测试要跑在修复的父提交上）；计划写"并行收尾"是错的，至少是"逐任务伴随"而非独立并行；② 回滚验证不能改产品代码长期存在，需要脚本化（`git stash` 风险大，建议在临时分支做并删除）。
4. **验收可证伪吗？** 计划"新增 ≥18 条测试 + 回滚确认变红"**可证伪 ✓**，但要写清：哪 18 条、每条对应哪个修复、回滚的是哪个 hunk。补 `negative_controls_count >= 18` 的清单文件（如 `docs/evidence/plan_audit/B7_NEGATIVE_CONTROLS.md`）。
5. **工期**：2.5–4 计划日（1 写 + 1.5–3 破坏性验证）。计划 1–2 → **×2 低估，标红**。
6. **依赖/顺序**：**B7 不能独立成波次**；应改为"A/B 每个修复合并时同步交 1–2 条负向对照"，把 B7 拆散进 B1–B6，只保留一个收尾核对任务（0.5 天）。
7. **判定**：**可落地（照写）**——但**顺序改**：不并行，改为"伴随每个修复"。

### B8 多体语义与装配导出拓扑修复（计划 2–4 天，新增）

1. **根因属实吗？计划的两个前提一对一错，必须纠正。**
   - **`N 个分离体 → 恒 1 CLOSED_SHELL` 是写出器 bug，且同时是数据模型缺陷。** 已复核实测数据（`docs/evidence/deep_test/raw/matrix_raw.json` 记录 20，`s10b_union_disjoint.aether`，N=2）：最终快照 `faces=12, edges=24, vol=127999.99999999997, bbox=[0,0,0]-[140,40,40]`，导出 STEP：`MANIFOLD_SOLID_BREP=1, CLOSED_SHELL=1, ADVANCED_FACE=12, PLANE=12, PCURVE_like=72, dangling_refs=0`。→ **模型确实是两个分离体（几何/体积/面数都对），错在写出器把 12 个面塞进 1 个 CLOSED_SHELL**（`step_io.rs:743-744` 恒定只写一个 `CLOSED_SHELL`；faceted 路径 `:621` 同样一个）。所以**不是"模型本来只有一个 solid"**，"多体 STEP 写出修复"没有修错地方——但**只修写出器不够**：`BRepSolid` 只有扁平 `faces: Vec<BRepFace>`（`brep.rs:83-95`），**没有 shell/body 分区**，写出器无法知道有几个连通体，必须先从拓扑算连通分量或给 `BRepFace` 加 shell_id。
   - **"两个 `let` 只导出最后一个"不是写出器 bug，是求值器的既定单零件语义。** `evaluator.rs:63-114`：每个 pipeline 从头 `current_handle=None`，`final_handle = current_handle`（`:118`）= **最后一个 pipeline 的最后一个句柄**；导出走 active solid → 只有最后一个 `let`。这是"一个模型 = 一个零件"的设计，不是缺陷。计划把它和 N2 并列成"多体问题"，会让执行者去改 `evaluator` 的 `final_handle` 语义（会破坏 178/241 里大量依赖最后 let 的测试）。
   - **零间隙求交导出"合法"STEP（1,801 B）**：属实（`DEEP_TEST_SUMMARY.md:35`），根因 = 空实体没被拒绝（与 B2 的空布尔规则同一处）。
2. **修法可行吗？**
   - 写出器：可行。最小正确解两条：**(i) 计算连通分量**（`BRepEdge` 已有 `adjacent_face_ids`，用并查集 10 行）→ 若 >1，写 `COMPOUND` 或多个 `MANIFOLD_SOLID_BREP`；**(ii) 复用已有能力**：`step_io.rs:762 compile_assembly_to_stp_string` 已能写多零件层次 STEP（15A 给 82 件用过），把 N 个连通体当 N 个 instance 即可，**不需要新写 STEP 语法**。
   - 语义：**不要在本轮做**。`part()` 新语法要过 lexer/parser/AST/evaluator/导出/MCP 六层，且与"单 final_handle"语义冲突（上面已证），是独立任务（应归 15D 或单独立项，≈5–10 计划日）。
3. **隐藏地雷**：① 改 `write_step` 输出会撞 T6 导出往返门（断言文本含单一 `MANIFOLD_SOLID_BREP`）与 `export_roundtrip_gate.rs` 的 6 组合；② 多体 + `exact_brep`：`ExactManifoldSolidBRep` 有 `void_shells` 概念（`exact_brep.rs:1168` 用到 `comp_count`），多体是否走 `BREP_WITH_VOIDS` 是错误方向（voids ≠ 分离体），要明确拒绝；③ OCCT 路径写多体本来就拒绝（`io.rs:read_step` 拒 >1 实体，`D11`），两后端行为要一致声明。
4. **验收可证伪吗？** 计划"`CLOSED_SHELL` 数与实体数一致"可证伪 ✓（但**前提是快照能报实体数**——现在 `faces` 有、`shells` 没有，需先加字段或从 STEP 解析计数）。替代：`disjoint_union_of_2_step_has_2_shells`（解析或外部工具计数 `CLOSED_SHELL == 2` 且 `ADVANCED_FACE == 12`）、`disjoint_union_of_10_faces_grow_with_n`（N=2/10 面数单调增，**不要断言 N=100**——N=100 的 6 面数据我**未能复现/未验证**，`matrix_raw` 只有 N=2）、`zero_gap_intersect_exports_nothing`（断言 `Err` 且 `/api/export/stp` ≥400）。
5. **工期**：写出器部分 2.5–4 计划日（连通分量 + 装配复用 + 6 条测试 + 撞既有门禁的修复）；若含 `part()` 语义 6–10。计划 2–4 → **拆开后写出器部分基本合理，但"语义明确化"半条严重低估**（标红）。
6. **依赖/顺序**：B8 应在 B2（空实体规则）之后；B1 之后（导出状态码）；**不应与 B5 并行**（B5 改选择器，B8 改导出，虽不写同一文件，但都要跑同一批 occt 门禁，串行更稳）。
7. **判定**：**可落地（需修改）**——拆出语义任务、只做写出器、补 shell 计数口径。

### B9 参数校验与静默夹取（计划 1–2 天，新增）

1. **根因属实吗？三处已定位、一处未定位。**
   - `pattern` 夹取：属实，`crates/aether-lang/src/evaluator.rs:694` `.clamp(1, 32)`；`linear_pattern`：`:721-722` `count_x/count_y .clamp(1, 16)`（对应 deep_test"48→32、100000→16×1"）。
   - `thread="M8"`：属实，`evaluator.rs:335-345` 只把默认孔径改成 9.0（间隙孔），**完全不产生螺纹**，也不报不支持。
   - `R20 圆角 on 10 mm 盒 → 118.5 mm³ "成功"`：与 B2 的前置可行性同一根因（无 r 上界检查）。
   - **未定位**：负尺寸 → 负体积。`create_box`/`create_cylinder` 在解析内核里的负尺寸入口我**未逐行确认**（OCCT 侧 T1 已做退化输入显式 Err，契约 D13 附注；解析侧未查）→ 执行者第一步必须定位。
2. **修法可行吗？** 可行，但"要么实现螺纹、要么拒绝"里的"实现螺纹"应直接排除（`mechanical_features.rs:1110+` 有 `hex_bolt_threaded_brep` 自由函数，但 DSL 的 `drill_hole(thread=)` 要接螺旋扫掠 + 布尔，成本 ≫ 2 天，且不在"可信化"目标内）。**决策必须是"显式拒绝 + 提示用 `hex_bolt_threaded_brep` 路径/未来任务"**。
3. **隐藏地雷**：① `pattern` 夹取改成 Err 会**打破既有合法用例**（有些模型可能依赖 32 上限的截断行为；82 件里是否有 count>32 需先 `grep` 确认）；② 参数校验放在 evaluator 会让"越界即错"覆盖所有算子，注意 `draft`/`count`/`radius` 的**物理下界**各不相同（如 `fillet r>0`、`shell t≠0`、`spacing>0`），不能一刀切 `>0`；③ `drill_hole(thread=)` 的显式拒绝是对**既有可用路径**的收缩（现在至少出间隙孔），验收要写"拒绝时错误文本给出替代做法"，否则用户受损。
4. **验收可证伪吗？** 计划"6 个案例全部变成显式错误或带 lossy 标注"可证伪 ✓，但"合法用例不受影响"空洞。替代：`pattern_count_above_32_is_an_error_not_a_clamp`（断言 Err 且文本含 `count`/`32`）、`linear_pattern_count_above_16_is_an_error`、`thread_argument_is_rejected_with_workaround_hint`、`negative_box_dimension_is_an_error`（三个算子各一条）、`decompile_reports_lossy_above_0p1_percent`（用 EXAM 的 bracket +31.7% 模型，断言 `lossy:true` 且 `error_mm3` 实数）。**注意**：反向工程那条（N8）在 `aether-decompiler` crate，我**未查实现**，属未验证项。
5. **工期**：2–3 计划日（4 处代码 + 决策 + 6 条测试 + 82 件回归）。计划 1–2 → ×1.5，**边界红**。
6. **依赖/顺序**：与 B2 的"前置可行性"合并实施（同一处 `radius` 校验）；独立于 B5。
7. **判定**：**可落地（需修改）**——补"负尺寸入口定位"与"thread 决策"。

---

## 3. Phase 15C 逐条

### C1 质量属性 / 惯量 / 密度出口（计划 1–2 天，性价比最高）

1. **根因属实。** `ConstructiveStepSnapshot`（`crates/aether-contracts/src/lib.rs:232-251`）只有 volume/area/center_of_mass/bbox/watertight，**没有 density/mass/inertia**；而 `SolidMetricsContract.inertia_world_origin_unit_density: Option<[[f64;3];3]>` 已存在（契约 D5），OCCT 侧已实测算出（`crates/aether-app/tests/occt_capability_eval.rs:669-720`，平移盒 `Iyy=4.4166666667e11`），解析侧恒 `None`。MCP 面 24 工具里无质量属性工具（`list_24_mcp_tools`）。
2. **修法可行吗？** 可行，且**不需要加第 21 个 trait 方法**：`solid_metrics`（trait #16，`contracts:374`）已经返回含 inertia 的契约，snapshot 里没有 → 只要 `export_snapshot` 填上即可（OCCT 实现 `export_snapshot` 在 `aether-kernel-occt/src/metrics.rs`）。质量 = volume × density：**密度从哪来？** 计划写"密度 7850"是验收用例，但产品语义要定义（`@param density` 或 `material(name)`），否则 `mass_kg` 无从计算。这是**计划缺的定义**（补一句即可）。
3. **隐藏地雷**：① 加字段到 `ConstructiveStepSnapshot` 会让一批"结构体字面量"测试编译失败（如 `aether-mcp/src/server.rs:755`）；② `/api/snapshot/:i/binary` 的 64 字节包头（`commands.rs:51-95`，`version:1`）**不读**这些字段 → 加字段安全，但若要进二进制包必须 bump version（会破坏现有 GUI 客户端）；③ 契约 D5 明确"不许返回全零矩阵冒充"，解析侧必须 `None` → 验收要含解析侧 `mass_kg==None` 的负向断言。
4. **验收可证伪吗？** 计划的两条**可证伪 ✓**（100×80×50 + 7850 → 3.14 kg，我核过：4e-4 m³ × 7850 = 3.14 kg；平移后 Iyy 世界原点）。补：`analytic_backend_reports_no_mass`（`None`，不得 0）、`mass_tool_lists_unit_and_density`。
5. **工期**：1.5–2.5 计划日。计划 1–2 **合理**（略低，因要改契约 + 修多处字面量）。
6. **依赖/顺序**：**C2 依赖 C1**（BOM 要质量），计划把它们写成并行（§6"可与 C2 并行"）是**错的**；C1 应排在 C2 前。
7. **判定**：**可落地（照写）**——补"密度来源"定义。

### C2 装配产品入口 + BOM + 干涉报告（计划 4–6 天）

1. **根因属实。** `crates/aether-assembly/src/mates.rs` 已有 `AssemblyPartInstance`(:23)、`MateConstraint`/`dof_removed`(:96-109)、`AssemblyGraph::{add_part,add_mate,solve_mates,generate_bom}`(:160-260,:645-660)、干涉检测(:568)；但 `.aether`/MCP/CLI **零入口**（MCP 24 工具里只有 `aether_assemble_kinematic_joint`/`aether_simulate_mechanism_motion`，是运动学演示，不是装配）。82 件是写死的构建器（`chassis.rs/porsche911.rs/turbofan_engine.rs`，不经 trait，`LEAD_PROBES.md:73-79`）。
2. **修法可行吗？** 可行但**范围被低估成"接线"**。要新增 `part()/mate(...)` 就必须改：`aether-lang` 的 lexer/parser/`ast.rs`/`evaluator.rs`（新语句种类 + 多实体环境）、`aether-assembly` 的实例从 `BRepSolid` 换成内核句柄（或反过来）、导出（多零件 STEP 用 `compile_assembly_to_stp_string`，存在）、HTTP/MCP 工具、BOM（质量依赖 C1）、干涉（两两 `boolean_intersect`，已有）。**这是语言层任务**，与 15A 的 T5（路由层，838 行）不同量级。
3. **隐藏地雷**：① 单零件语义（`evaluator.rs:118 final_handle`）与"多零件装配"直接冲突——`part()` 一旦引入，导出/快照/选择器全要按 part 作用域改，**会动摇 B8 讨论的同一条语义**；② `AssemblyPartInstance` 的几何类型（`BRepSolid`）与 trait 句柄并存 → 会出现"两套真相"（这正是 C5 要避免的）；③ 干涉用 boolean 求交在"名义 0 间隙"时会得到 `watertight=false` 空实体（EXAM §2.5），必须先让空交集是**可区分的状态**（B2 的空布尔规则）。
4. **验收可证伪吗？** 计划"能装配 3 件以上、输出 BOM + 干涉体积；与 82 件互不影响"——前两句可证伪但**没给数字**；"互不影响"**不可证伪**（空洞，应写成"82 件 FACETED 计数仍 7/82 且 chassis STEP 逐字节不变"，这是可执行的既有门禁）。替代：`three_part_assembly_bom_has_3_rows_with_mass`、`interference_volume_matches_closed_form`（用 EXAM 的 248.43 mm³ 注入案例，±0.5%）、`nominal_zero_clearance_reports_no_interference_not_empty_solid`、`chassis_step_bytes_unchanged`（sha256 对照）。
5. **工期**：9–15 计划日（语言层 3–5、装配语义与句柄 3–5、BOM+干涉报告 2、测试与 82 件回归 2）。计划 4–6 → **×2 低估，标红**。
6. **依赖/顺序**：**C1 → C2**；B8 的"多体语义"应与 C2 合并设计（否则两处各定义一套"零件"）；C2 不依赖 B5（计划把 C2 排 B5 后，只是因为 occt 下零件建不出——但 C2 可以在默认构建交付，不必等 B5）。
7. **判定**：**可落地（需修改）**——缩到"装配子集 + 显式语义"、拆出 `part()` 语言任务、依赖改 C1 先行。

### C3 2D 工程图最小闭环（计划 5–8 天，最贵）

1. **根因属实。** HLR 只有几何：`crates/aether-kernel/src/hlr_drafting.rs:21-41`（`HlrSegment2D`/`HlrViewProjection`/`project_view`）、`:198 export_three_view_svg`、`:251 export_three_view_dxf`（只写 LINE/CIRCLE）、`:312 export_section_cut_svg`。**全仓没有 DIMENSION/TEXT 实体**（EXAM §2.6 实测 0 DIMENSION/0 TEXT）。
2. **修法可行吗？分两半，一半可行、一半要先定义。**
   - 可行：DXF 里加 `DIMENSION`/`TEXT` 实体 + 标题栏（`export_three_view_dxf` 是自写文本生成，扩写即可）；剖视（已有 `export_section_cut_svg` 的剖面几何）；A3 图框（纯文本）。
   - **要先定义**："从 3D 约束映射 2D 尺寸"的**源只有两个**：`@param`（`ast.rs:24-25`，带 `tolerance_upper/lower`）与草图约束（`ast.rs:48-52 SketchItemAst::Constraint{kind,args,scalar}`，求解器 `aether-math/src/sketch_solver.rs:43-44` 有 DistancePointPoint/DistancePointLine）。**特征参数（`box(dx=100)`）只是调用实参，没有可视化实体可挂靠**。所以：
     - 草图驱动的零件：可把草图约束投影成 2D 尺寸（值来自 `scalar`，1e-6 可断言）；
     - 特征驱动的零件（含 HTC180）：只能出"参数表式尺寸"（文本 + 引线到视图边界），**不能断言"尺寸与 3D 一致"到某个具体几何元素**。
   - 计划没说这个边界 → 执行者会做出"看起来很对但不可关联"的图，正好是它要避免的静默错误。
3. **隐藏地雷**：① 尺寸关联是**几何-拓扑匹配**问题，与 D1（TNP）同源；没有持久 id，尺寸在参数重生后会指向错元素——所以 C3 的"可读"必须定义成"一次性出图"而非"关联更新"；② 剖面线（hatch）与剖视图是两件事，计划把"至少支持主视图 + 一个剖视"写在一起，成本差 3 倍（剖视需要剖面轮廓闭合 + 剖面线）；③ `hlr_dxf` 现在由 MCP 导出 bundle 产出（`server.rs:217-220`），加尺寸后 bundle 体积/契约要动。
4. **验收可证伪吗？** "一道考题能出可读的 A3 图（视图+尺寸+标题栏+DXF），尺寸值与 3D 一致（1e-6）"——"可读"**不可证伪**，"尺寸值与 3D 一致"在特征参数上没有对象。替代：`dxf_has_title_block_with_4_fields`（断言 DXF 里 `TEXT` 含图号/材料/比例/日期）、`sketch_constraint_dimension_value_equals_3d`（选一个 `@param` 驱动的板，断言 DXF 里 `DIMENSION` 的测量值 = 参数值 ±1e-6）、`section_view_contour_closed`（剖面轮廓闭合、面积 = 闭式解 ±1%）、`a3_sheet_frame_exists`。
5. **工期**：10–16 计划日（尺寸模型 2–3、DXF 实体与图框 2–3、剖视 2–3、标题栏/布局 1、测试与 1e-6 对账 2）。计划 5–8 → **×2 低估，标红**。
6. **依赖/顺序**：C3 独立于 B6，但 **C5 依赖 C3**（C5 的验收含"带尺寸 2D 视图"）；C3 依赖 C1？不必（质量表可后加）。D2 依赖 C3（图纸标注）。
7. **判定**：**可落地（需修改）**——先定"尺寸源 = 草图约束 + 参数"、把剖视与尺寸拆两步。

### C4 STEP 导入入口（计划 2–3 天）

1. **根因属实。** trait 有 `read_step`（`contracts:406-421`，默认 `Err`），两后端都实现了（`aether-kernel-occt/src/io.rs:64-129`；解析侧经 `read_step_analytic_first`，`auto_kernel.rs:384-403`），但 **MCP 面无导入工具**——代码注释直接写着："`read_step`, has no workspace consumer because the MCP surface exposes no import tool"（`crates/aether-mcp/src/tools.rs:331`）。CLI 也无线。
2. **修法可行吗？** 可行且是 15C 里最"接线式"的任务：加 `POST /api/import/stp`（`server.rs` 新路由）+ MCP 工具 `aether_import_step`（`tools.rs` 加定义与 dispatch）+ 让 active solid 指向导入句柄 + 导出/测量自然可用（都跟随 handle）。
3. **隐藏地雷**：① **验收"用自己导出的做双向测试"有两个坑**：(i) 默认构建导出的可能是 **FACETED_BREP**（`step_io.rs:555-566`），解析 parser 能不能读回 unchecked；(ii) OCCT 导出的 AP214 被解析 parser 读成**静默空实体**（契约 D9 实测 6 种体全 `volume=0`）→ `read_step` 必须按 D16#20 回落 OCCT，否则导入"成功"但得到空件——**这正好是计划要消灭的静默错误**；② 导入后"能参与装配"依赖 C2（未做）；③ 大 STEP（1.8 MB occt 下壳）解析耗时未测。
4. **验收可证伪吗？** 计划两条可执行，但需写死：`import_roundtrip_of_analytic_step_preserves_volume_within_1e-6`（用夹具板 21 面那件，已知 545,147.3503）、`import_roundtrip_of_occt_step_uses_occt_backend`（断言 `backend_of(handle)==Occt`）、`import_garbage_returns_4xx`（负向）、`import_multi_solid_step_is_refused`（复用 D11 既有测试的 payload）。
5. **工期**：2.5–4 计划日。计划 2–3 **基本合理**（偏低一点，因要处理两后端回读语义）。
6. **依赖/顺序**：B1（状态码）之后；C2 之前可做（"导入后能参与装配"这句要么删要么等 C2）。
7. **判定**：**可落地（照写）**——把"能参与装配"从验收里去掉或标注依赖 C2。

### C5 恢复 OCCT 模式下的解析专属通道（计划 2–3 天）

1. **根因属实。** `AutoKernel` 字段私有（`auto_kernel.rs:139-146`），只有 `backend_of`（`:186-195`）与 `fallbacks`；P1 已登记（`PHASE15A_WORK_ARCHIVE.md:94` §8#1）：5 项解析专属能力（精确剖面/G0–G2/曲率/SDF/IGES+HLR）只能 `tool_unsupported`。
2. **修法可行吗？** 技术上可行（加 `pub fn analytic_solid(&self, handle) -> Option<&BRepSolid>` 或返回 clone；`HybridGeometryKernel::get_solid` 返回的是锁内引用，需要 clone 或闭包式访问器 `with_analytic_solid(h, |s| …)`——后者更安全，避免把 `&BRepSolid` 引出）。**但它救不了目标场景**：`--features occt` 下 HTC180 这类件在**第一个退化布尔之后**由 OCCT 拥有，解析侧**根本没有对应几何**（D16 R三步桥是单向的，D9 明确 OCCT→解析不可用）→ 访问器只能返回 `None`，5 个通道仍然 501。所以 C5 的实际收益 = "OCCT 模式下**全程解析**的简单件（无圆角/无锥面/布尔未退化）恢复 IGES/HLR/剖切"。**这值得做，但不是计划期待的那件事。**
3. **隐藏地雷（这是 C5 被判"欠定义"的原因）**：① 只读访问器会不会变"两套真相"：会（`AutoKernel.handles` 里 Analytic 分支与 `HybridGeometryKernel` 的表是同一份，没问题；**但如果访问器 clone 出 `BRepSolid` 供导出，导出的是"该句柄最后一次解析状态"**——只要句柄归属是 Analytic，二者一致，风险可控）。真正的风险是**未来有人用它对 OCCT 句柄做"近似"** → 必须在类型上只允许 `BackendRef::Analytic`（返回 `Option`，`None` 即不可用）；② 契约 D10 要改（"句柄表私有"→"只读诊断访问器"），必须出契约勘误；③ 5 个通道的 3 个 mcp `cfg` 门停可以撤销（`PHASE15A_WORK_ARCHIVE.md:94,113`），但那是逐函数门停，改动面不小。
4. **验收可证伪吗？** 计划"`--features occt` 下同一零件能同时导出 MANIFOLD AP242 STEP + IGES + 带尺寸 2D 视图"——**三个目标各由不同任务负责**（AP242=B6 未决、带尺寸 2D=C3 未做），所以这条验收**依赖两个未完成任务**，不可单独验收。替代：`occt_mode_analytic_handle_exposes_brep_and_iges`（断言导出 IGES >0 字节且格式合法，用一件"全程解析"的件，如夹具板）、`occt_owned_handle_accessor_returns_none_and_channel_stays_501`（负向，防两套真相）、`five_channels_report_same_reason_shape`。
5. **工期**：3–5 计划日（访问器 + 契约勘误 + 5 通道逐个接线 + 3 处 cfg 门恢复 + 测试）。计划 2–3 → ×1.5–1.7，**红**。
6. **依赖/顺序**：C5 **依赖 C3**（验收的一半）与 B6（另一部分）；计划把 C5 排在 C3 后是对的，但要删掉验收里不属于它的部分。
7. **判定**：**欠定义**——补"访问器的签名与返回类型、只对 Analytic 句柄生效、契约 D10 勘误、验收口径"。

---

## 4. Phase 15D 逐条

### D1 拓扑命名（TNP）（计划 10–15 天）

1. **根因属实。** 现状 id 是 `TopoShape` 裸堆地址（契约 D7.2，`T15.0b_contract.md:107-109`："同一构造两次得到不同 id；`clone` 后全变；`clean()` 在 fillet 结果上会重编号"）。解析侧 `BRepFace.face_id/edge_id` 是枚举序号（`brep.rs:751-762`），重生后完全重排。**仓内没有任何持久身份**。
2. **修法可行吗？** 可行但这是**阶段级工程**：需要 (i) 给面/边生成持久键（几何指纹 + 拓扑邻域签名），(ii) 每次重生后做匹配与继承，(iii) 选择器（`query_selector`）与装配配合改用持久键，(iv) 退化/分裂/合并面的歧义策略。计划只写"给面/边稳定持久 id；改参数后特征树/选择器/配合仍有效"——这是目标不是动作。
3. **隐藏地雷**：① 与 D7.2 的 `u64→u32` 映射"同一 handle 同一版本内有效"直接冲突（新层不能复用 u32 命名空间）；② 82 件回归（选边/DFM/出图全部改语义）；③ OCCT 侧 `iter_history()` 只给一步之内（契约 D7.2 末），跨多步靠不住 → TNP 只能在解析侧先做，两后端会分裂。
4. **验收可证伪吗？** "改任一参数特征树不崩"**不可证伪**（崩不崩太弱）。替代：`param_change_keeps_selected_face_ids`（同一 `edges(convex && parallel(+Z))` 在 dx 100→120 后选中数不变且持久键集合交并比 ≥ 某阈值）、`fillet_survives_wall_param_change`（改壁厚 ±10%，圆角仍在同一 8 条棱）、`82part_selector_snapshot_diff_is_empty`（快照化选边集合，逐件对照）。
5. **工期**：15–25 计划日（比计划高 50%+，因为含匹配/歧义/82 件回归三块硬骨头）。**标红。**
6. **依赖/顺序**：D1 必须在 15B/15C **之后**（需要稳定的表示层，不能在 B8/C2 还在改语义时做）。计划放 15D 正确。
7. **判定**：**可落地（需修改）**——把验收改成"持久键 + 选择器重绑"的可断言形式，并补歧义策略。

### D2 公差 / GD&T（计划 8–12 天）

1. **根因属实吗？半真。** `@param` **已经**支持上下偏差：`parser.rs:198-199` 写 `tolerance_upper/lower`，`ast.rs:24-25` 有字段；STEP 写出器**已经**有 `StepPmiAnnotation::{DatumFeature, GeometricTolerance, DimensionalSizeWithTolerance}`（`step_io.rs:463-501`）。真正缺的是：**这些公差从未被填过**——`exact_brep.rs:875` 的 `pmi_annotations` 全仓 5 处构造都是 `vec![]`（`class_a_surf.rs:1509`、`exact_boolean.rs:3103/3364/4608` 等）。所以 D2 的根因是"**解析器收了、写出器能写、中间没人传**"，不是"公差不是一等公民（无语法）"。
2. **修法可行吗？** 可行，但计划写的四件事（参与 DFM、装配间隙、图纸标注、检验表）里，**"参与 DFM/装配间隙"是语义决策**（公差是±范围，DFM 判据要不要按最坏情况？），不是接线。建议先做最小闭环：`@param ±` → snapshot 字段 → AP242 PMI → 图纸标注（依赖 C3），DFM/装配推后。
3. **隐藏地雷**：① 公差一旦进 AP242 PMI，导出往返门（T6）与 `step_census` 的断言要加 PMI 计数；② "公差参与几何"是错的（名义几何不变，只有报告/标注用），计划措辞容易让执行者去改几何；③ D2 依赖 C3（图纸标注）与 D1（标注关联），计划把 D2 放在 C3 后是对的。
4. **验收可证伪吗？** "公差能参与 DFM/装配/图纸"**不可证伪**。替代：`param_tolerance_reaches_step_pmi`（断言 STEP 里有 `GEOMETRIC_TOLERANCE`/`DIMENSIONAL_SIZE_WITH_PATH` 且数值 = @param 偏差）、`dfm_report_uses_worst_case_when_tolerance_present`（构造 ±0.05 + 拔模 1.0°，断言按最坏情况报告）、`drawing_dimension_carries_tolerance`（DXF `DIMENSION` 的 text 含 ±）。
5. **工期**：9–14 计划日。计划 8–12 **接近**（略低）。
6. **依赖/顺序**：D2 依赖 C3；D2 的 PMI 是 B6 选"AP242"分支的唯一实质收益——**B6 与 D2 应该合并排序**（先 D2 再接 AP242）。
7. **判定**：**欠定义**——补"公差语义（只影响报告/标注，不改几何）"与"最小闭环范围"。

### D3 性能与规模（计划 5–8 天）

1. **根因属实吗？部分属实、部分已被缓解。**
   - 48 孔阵列 17 s（超线性）：根因是 `evaluator.rs:701-716`（`pattern_circular`）**每孔一次 `create_cylinder` + 一次 `boolean_op`**，且每次布尔都重建整个 B-Rep（`brep.rs:482` 全量重建 + T-junction 修复），必然超线性。修法 = **N 元布尔/批量切割**（解析侧按同一工具体集合一次 CSG）或阵列特征化——这是**新内核能力**，不是调优。
   - `/api/evaluate` 24 MB 响应：**已有开关**（`server.rs:57` `include_mesh` 默认 true；`:77-83` 轻量路径把 mesh 数组剥掉）。所以这条要么是"改默认值"（1 行 + 客户端确认），要么是"流式/分页"。计划把它当 5–8 天里的一项，偏高。
   - 内存上限：未测（计划未给当前基线）。
2. **修法可行吗？** 可行，但要认清"N 元布尔"会撞 `exact_boolean.rs`（5592 行）与 241 测试；这不是"性能任务"，是"布尔内核重构"。若只做"缓存/批量工具体"，风险可控（预计 3–5 天）。
3. **隐藏地雷**：① `include_mesh` 默认改 false 会破坏既有前端/测试（`server.rs:531` 有专门测试）；② 布尔合并会改变 `volume_delta` 时间线语义（每孔一条快照 → 一条），破坏依赖快照计数的测试与 GUI 时间线；③ OCCT 模式下 N 元布尔无 API（cadrum 逐个），两后端分裂。
4. **验收可证伪吗？** 计划"大件性能达标"**空洞**。替代：`48_hole_array_under_5s_default_build`（当前 17 s，目标需 Lead 定）、`evaluate_payload_without_mesh_under_2mb`、`memory_peak_under_1gb_48holes`（需要测量脚本）。
5. **工期**：7–12 计划日（4 个方向，其中 N 元布尔 3–5）。计划 5–8 → 略低（×1.4）。
6. **依赖/顺序**：D3 **必须在 B2 之后**（布尔重构会动不变量所在处）；与 D1 的先后无强耦合，但都改核心，串行。
7. **判定**：**可落地（需修改）**——删掉已缓解的 24 MB 项或改成"默认值决策"，把 N 元布尔单列。

### D4 CI / 可移植 / 可靠性（计划 2–3 天）

1. **根因属实吗？** 部分：**"ubuntu 实跑 CI"不是代码问题，是基础设施问题**——`PHASE15A_WORK_ARCHIVE.md:244`（§8#2）明确："本机无 runner、仓库无 remote"，`ci.yml` 已写好（同档案 `:59`）但从没在 Linux 跑过。所以计划把它列为 2–3 天的本地任务是**性质错误**。
2. **修法可行吗？** 本机能做的只有：错误注入测试（`crates/aether-app/tests/` 注入导出/求值失败）、`--no-default-features` 纯解析构建复验、脚本自检。**"ubuntu 实跑绿"必须由有 remote 的人启动**（push + CI minutes），不在本轮可执行范围。
3. **隐藏地雷**：Linux OCCT 资产（`CADRUM_PREBUILT_URL`）本机只**核对过 sha256**（档案 `:146`），未在 Linux 解压编译 → 首次实跑极可能暴露路径/链接问题（预判 1–2 天修）。
4. **验收可证伪吗？** "CI 在 ubuntu 实跑绿"可证伪但**不可在本机执行**。替代：`error_injection_matrix`（本机，N 个注入点各一条断言）、`no_default_features_build_is_clean`（本机 `cargo build -p aether-app --no-default-features` + clippy 0 warn）、`ci_yaml_static_check`（已有），并单列"需要 remote 的验收项（不可本地完成）"。
5. **工期**：本机 0.5–1 计划日；其余**外部阻塞**。计划 2–3 → **不可行（本机）**。
6. **依赖/顺序**：应在 15B/15C 收尾后（此时测试面稳定）。
7. **判定**：**不可行（给替代方案）**——拆"本机可做"与"需 remote"。

---

## 5. 依赖修正图（文字 + ASCII）

**计划 §6 的错**（4 处）：
1. **B2 与 B4 并列**：B2 的"全凸才启用体积不变量"依赖 B4 的凸凹标签正确（`features.rs:99` 注释即前提），并列会重演 T3b 误杀。
2. **B7"与 B1–B6 并行收尾"**：负向对照必须在修复的父提交上先红，不能脱离修复独立并行。
3. **B5 在 B8 之后但在 B6 之前**：B5 的"选择器语义"修完会改 B8 的选边/导出断言；B5 应在 B4 后、B8 前，且 B5 需契约勘误（与 B6 的契约/依赖决策一起做）。
4. **C1 与 C2 并行**：C2 的 BOM 要质量 → **C1 → C2**。

**修正后的依赖/波次**：

```
波次 0（决策，0.5–1 计划日，Lead 亲做，不写代码）
  ├─ D1 契约勘误包：D7.7（EdgeParallel 语义）/ D10（只读访问器）/ D9?（无需改）
  ├─ D2 B6 决策：接受 AP214 并写进交付口径  或  批准 cadrum fork spike（1 天，产出可否决）
  └─ D3 B5 重定义：拆成 B5a/B5b/B5c，删"能建出来"与"<15 s"

波次 1（独立小改，可并行 4 条）
  B1（状态码 + 旧快照拒绝）
  B3（拔模 √2）
  B9（参数校验/夹取，含 thread 决策）
  C4（STEP 导入入口；B1 之后）
  └─ 每条交付时附带 1–2 条负向对照（B7 拆散执行）

波次 2（语义链，串行）
  B4（凸性定位 + 修判据 + 82 件选边对照）
   └─► B2（不变量，层 = 求值器；依赖 B4）
        └─► B8a（写出器多连通 shell / 显式拒绝；空实体规则引用 B2）
              └─► B8b（多体/零件语义：与 C2 合并设计，单立任务，不属 15B）

波次 3（OCCT 可信化，串行）
  B5a（EdgeParallel 语义 + 勘误 + 两后端一致）
   └─► B5b（DSL 暴露 WithinSphere + OCCT 侧可行性预检/建议半径）
        └─► B5c（失败诊断与预算中止；不做 "<15 s"）
  B6'（按波次 0 决策执行：文档口径 或 fork）
  B7 收尾核对（负向对照清单 + 逐条破坏性验证）

波次 4（交付链）
  C1（质量/惯量）
   ├─► C2（装配入口子集 + BOM + 干涉；BOM 依赖 C1）
   └─► C3（2D 图纸：先尺寸源定义，再 DXF/标题栏，再剖视）
        └─► C5（只读访问器 + 5 通道恢复；验收只对"全程解析件"）
  C4 已在波次 1；C2 的"导入件可装配"等 C2 完成后再接线

波次 5（工业化，串行）
  D2（公差最小闭环：@param→PMI→图纸；在 C3 后）
   └─► D1（TNP：持久键 + 重绑 + 82 件回归）
        └─► D3（N 元布尔 + 默认值决策；在 B2 后）
  D4：本机部分随波次 4/5 顺手做；"ubuntu 实跑"标为外部依赖
```

**关键路径（修正后）**：`B4 → B2 → B8a → B5a → B5b → B5c → B6'` 与 `C1 → C2`、`C3 → C5`、`C3 → D2 → D1 → D3`。

---

## 6. "90% 可行性"这一节

**问题**：15B 的 9 个任务里，有没有"看起来能修、实际修不动"的？**有两条，且都集中在同一类错误——把"诚实"当成"修好"。**

| 任务 | 看起来 | 实际 | 概率判断 |
|---|---|---|---|
| **B5** | 3–5 天让真实零件在 OCCT 下建出来 | (a) `EdgeParallel` 语义 90% 可修（1–2 天，需勘误）；(b) 469 边圆角：**"让这个零件建出来"≈15–25%**（需要用户改模型 + 新的局部选择器 + OCCT 几何上仍可能装不下）；(c) "整件 <15 s" ≈ **10–15%**（需要先消掉退化和桥，不在 B5 内）；(d) "失败时给可操作诊断" ≈ 80% | **B5 按原验收全达标 ≈ 10–15%**；改成三小项后 **80–90%** 可交付"诚实诊断 + 局部可用" |
| **B6** | 1–2 天统一 AP242 | 只有两条真路：接受 AP214（0.5 天，但等于修改需求）或 fork cadrum（3–5 天）；**"改头" = 制造更隐蔽的静默错误**（头 AP242 + 实体 AP214） | 走"改头"的失败概率 ≈ **100%**（会产生假 AP242）；走 fork 成功 ≈ 70%（C++ 工具链本机能编，D13 已证）；走接受 AP214 = 100% 可交付 |

**其余 7 条**：B1/B3/B7/B8a/B9/C1/C4 都是"可修"（概率 85–95%），主要风险是回归面（既有断言、82 件、导出往返门），不是能力。

**所以 90% 目标要不要调整？要，但要改的是口径，不是数字。**
- 如果 90% 指"**15B 结束后 90% 的建模/导出场景在出错时给出正确错误**"→ **可以保留**（事实上可做到 95%+，因为"拒绝"总是能做到）。
- 如果 90% 指"**90% 的真实零件能建出来并交付**"→ **必须下调到 60–70%**，因为 B5 的"能建出来"与 B6 的"AP242 真解析体"两条在本轮范围外。
- 建议在计划里把这两句话**分开写**，并在 §10 的"15B 完成"里删掉"真实零件能建"这一条，改成"真实零件失败时**给出可操作诊断**（哪一步/哪条边/建议半径/替代做法）"——这才是 15B 能承诺的东西。

---

## 7. 未验证清单（执行者必须补的实验）

| # | 未验证项 | 需要的实验 |
|---|---|---|
| 1 | B4 的凸凹翻转是否真由"绕向/法向不一致"引起 | 三组受控实验：盒（基线）→ 盒+孔（6/12 错）→ 盒+孔但布尔换顺序；打印每条棱的 `n1,n2,t,bend,dihedral`，找符号翻转的那 6 条与 `adj[0]` 来源面 |
| 2 | B8 的 N=10/100 面数恒 6 | 生成 N 体模型（N=2/3/10）跑 `/api/evaluate` + `step_census`，对照 `faces/edges/volume`；`matrix_raw.json` 只有 N=2（12 面/24 边），计划里的"恒 6 面"未复现 |
| 3 | B9 负尺寸 → 负体积的入口 | `grep` 解析内核 `create_box/create_cylinder/extrude_polygon` 的尺寸校验点，逐点构造 3 个负尺寸用例 |
| 4 | C3 的 DXF 读回校验 | 本机无外部 CAD；需决定"用 DXF 文本断言"还是引入 dxf 解析库（新增依赖要 Lead 批） |
| 5 | B5 的 469 条凹边数 | 用既有二进制（`target/debug/aether-app.exe`，默认构建）跑 HTC180 下壳，`query_selector(edges(concave))` 计数；再构造 `within_sphere` 选中数对照（需先暴露 DSL） |
| 6 | C2 的 `AssemblyPartInstance` 几何类型 | 读 `crates/aether-assembly/src/mates.rs:23-60`，确认是 `BRepSolid` 还是句柄，决定装配与 trait 的桥接方式 |
| 7 | D3 的内存基线 | 48 孔模型跑 `/api/evaluate` 记录 RSS 峰值（当前无基线，"内存上限"无法验收） |

---

*本审查的所有代码行号基于 `HEAD=e601ff1`；doc 行号基于对应文件当前版本。凡标"未验证"者未做实验，不代表不存在。*
