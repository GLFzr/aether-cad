# Phase 15 设计文档：换内核，走向工业级几何能力

> **日期**：2026-12-03
> **依据**：`docs/AETHER_CAD_ASSESSMENT.md`（两份独立评估的统合）、`docs/INDUSTRIAL_AUDIT.md`、`docs/INDUSTRIAL_CHALLENGE.md`
> **决策**：用户在 A/B/C 三条路线中选择 **A —— 换内核（接 OCCT），保留上层**
> **状态**：设计已定，等待用户批准后进入 `writing-plans` 出执行计划

---

## 1. 意图与为什么

### 1.1 目标

让 AETHER-CAD 从一个"解析单件建模器"变成一个**能承接真实零件与整机设计的工业级 CAD 系统**：能建铸件（圆角/拔模）、能做装配与干涉校核、能出可下厂的图纸、能导出被第三方 CAD 无修复接受的 STEP。

### 1.2 为什么必须换内核（不是"打磨不够"）

两份独立评估（互不知情）收敛到同一结论，且都有实测支撑：

| 事实 | 数字 | 含义 |
|---|---|---|
| 自研内核能精确处理的解析求交 | **4 类**（平面-平面/圆柱/圆锥/球） | 离开它们误差千分之几且不报警 |
| 真滚球圆角 | 实现过、**因破坏水密被回退** | 团队已评估过成本并放弃 |
| 圆角实际形态 | `arc_steps = 2`，2 段折面，R6 偏差 **0.457 mm** | 能表达但结果错 |
| 抽壳件导出 | 内存 49,792 mm³ → STEP 400,000 mm³（**8×**） | 静默错件 |
| 干涉检测 | 平板互穿 1 mm 与 50 mm 均**检不出** | 装配校核不可信 |
| 顺序布尔 | 40 孔 **39.3 s**，200 孔不可行 | 交互式设计不可用 |
| 图纸 | 96 LINE + 4 CIRCLE，**0 DIMENSION** | 不可下厂 |
| 惯量 | `grep -r inertia` = **0** | 转子动力学无法起步 |

审计的判断（我认同）：5.86 万行内核里能精确处理的只有 4 类解析求交；抽壳/镜像/型腔穿孔三类导出缺陷是"没有统一拓扑/容差模型"的**同类症状**；工业内核的门槛是鲁棒性长尾（近似共面、退化边、极小面、自交、非流形），需要百万行级代码与几十年缺陷库。**这不是一个阶段能靠补功能达成的。**

### 1.3 为什么是 OCCT

| 选项 | 判定 |
|---|---|
| **OCCT（Open CASCADE）** | 唯一成熟的开源 B-Rep 内核，30 年积累，STEP AP242/IGES/DXF/图纸/圆角/抽壳/装配齐全。**选它** |
| Parasolid / ACIS | 商业授权，本项目无授权 |
| `truck`（纯 Rust） | 0.6 版本，几何算法远未成熟，重复自研的老路 |
| `fj-kernel`（纯 Rust） | 0.46 版本，自述 "early-stage" |

---

## 2. 可行性已验证（不是假设）

**这是本设计最重要的一节。** 在写任何计划之前，我已经在本机做了真实构建与功能探针，证据在 `docs/evidence/T15.0_occt_feasibility.log`。

### 2.1 绑定选型：`cadrum 0.9.2`（不是 `opencascade-rs`）

| | `opencascade` / `occt-sys`（bschwind） | **`cadrum` 0.9.2（lzpel）** |
|---|---|---|
| 许可 | **LGPL-2.1**（商业分发有传染性约束） | **MIT** |
| 构建 | 需 cmake + C++ 编译器（本机**两者都缺**） | **下载预编译静态 OCCT，无需 C++ 工具链** |
| 本机实测 | 未验证（缺前置条件） | **构建成功，18m24s** |
| API 覆盖 | 高 | 高（见下） |
| 成熟度 | 2023 起，205k 下载，单人业余维护 | 2026-03 起，16k 下载，单人维护，**更新更快** |

**结论：选 `cadrum`**。MIT 许可对本项目（可能商业化）是决定性的；预编译静态库绕开了本机缺失的 C++ 工具链。

**已知风险（必须记录）**：两个绑定都是**单人维护的年轻项目**。缓解措施见 §6。

### 2.2 本机实测结果（`T15.0_occt_feasibility.log`）

| 探针 | 结果 |
|---|---|
| 图元体积（cube/cylinder/sphere/cone/torus） | 与解析解误差 **1e-16**（探针里"cone 差 12.5%"是我算错公式，OCCT 正确） |
| 布尔体积（cube − bore） | 误差 **1.47e-16** |
| **抽壳** | 成功，6 面 → **23 面**；**STEP 往返体积误差 7.98e-15**（审计的 P0-1 缺陷在 OCCT 侧不存在） |
| **圆角** | 真圆弧（L=80 边 r6 切除 618.05 mm³，与解析解 80×(36−π·36/4) **完全一致**）；STEP 仍为 `MANIFOLD_SOLID_BREP`，往返误差 8.7e-16 |
| 倒角 | L=80 边 4 mm 切除 640.0 mm³，与解析解**完全一致** |
| **惯量** | `inertia()` 返回 DMat3，与解析解误差 **2e-16**（补上 `grep -r inertia = 0` 的缺口） |
| STEP 往返 | 18,988 B，含 `MANIFOLD_SOLID_BREP`/`ADVANCED_FACE`/`CYLINDRICAL_SURFACE`/`PCURVE`，**无** `FACETED_BREP`，往返体积 2.9e-16 |
| **性能** | 40 个顺序孔 **194.76 ms**（自研内核 39.3 s）→ **202× 加速** |
| 确定性 | 同一构造两次，体积 **bit-identical** |

**结论：换内核的所有致命缺口，OCCT 侧一次全部闭合，且精度到浮点极限。**

### 2.3 本机环境约束（必须写进计划的 Global Constraints）

- **无 cmake、无 ninja**：只能走预编译静态库路径，**不能**启用 `source` feature。`cl.exe` 不需要手动配置（`cc` crate 自行定位 MSVC，`CC/CXX/INCLUDE/LIB` 全不设也能编）
- **commit 余量随机器状态波动**（实测 1.8–8.9 GB）：`cargo build`/`test` 必须 `-j 1`，同一时刻最多 3 个 cargo 进程
- **冷构建**：预置 `OCCT_ROOT` 指向已解压目录 → **1m54s**；不预置则从 GitHub 下载压缩包约 **37 MiB**、解压后 **473 MB**，本机实测约 20–24 min（慢，不是挂死）。CI 必须缓存该目录或用 `CADRUM_PREBUILT_URL`
- 磁盘：OCCT 解压目录 473 MB + 构建产物

---

## 3. 架构设计

### 3.1 核心决策：内核作为可替换后端，而不是重写

保留现有全部上层资产（这是项目最有价值的部分）：

```
aether-contracts      GeometryKernelTrait（既有抽象，扩展而非替换）
aether-kernel    ─┐
                  ├─→ aether-kernel-occt  【新增】OCCT 后端实现
aether-kernel-analytic ─→ 既有 aether-kernel 退化为解析 fast path
```

- **`GeometryKernelTrait` 保留并扩展**：现有 14 个方法 + **新增 6 个**（`solid_metrics`、`solid_mesh`、`face_metadata`、`edge_metadata`、`write_step`、`read_step`，全部带默认 `Err` 实现）= **20 个**。`fillet_variable`/`draft`/`sew` 经可行性审查**不新增**（cadrum 无对应 API；拔模用显式 `Err` + 回退解析，圆角只用等半径）。
- **两个后端共存**：`aether-kernel`（解析，快，精确到 1e-16，但只覆盖 4 类求交）+ `aether-kernel-occt`（通用，鲁棒，慢一些）。
- **调度策略（已被契约 D16 取代，见 §7 第 14 条）**：~~先试解析 fast path，失败再 fallback OCCT~~ —— 这对圆角/倒角/抽壳是反的（解析的 `apply_fillet` 会"成功"地给出 2 段折面）。正确规则是**句柄归属优先 + 按能力路由**：图元/布尔/扫掠/变换走解析，圆角/倒角/抽壳/导出/指标走 OCCT；只有全部操作数是解析句柄时才允许 OCCT→解析 回退。**每次 fallback 必须记录原因**。

### 3.2 表示桥接（最关键的技术风险）

两套后端有两种几何表示，必须能互相传递。**不能**用网格桥接（丢精确性）。方案：

- **每个句柄在自己的后端里是权威**：`AutoKernel` 记录每个句柄的归属（`BackendRef`）。解析建出的体留在解析句柄表，OCCT 建出的体留在 OCCT 句柄表；**不做"全部搬到 OCCT"**。
- **桥只有一个方向**：解析 → OCCT 走 STEP（实测体积误差 `2.9e-16` / 带孔盒 `6.0e-12`）。**OCCT → 解析不可行**：`StepPart21Parser` 对 OCCT 写出的 6 类 STEP 全部返回 `Ok` 但 `volume=0, faces=0`（静默空实体，`R4_bridge.log`）。所以 OCCT 体的网格/元数据必须由 `cadrum::Solid::mesh` + `Face/Edge` 遍历生成。
- 解析后端的 `BRepSolid` 继续服务于它自己句柄的"网格/渲染/剖切"只读用途；**导出与指标按句柄归属选权威**（契约 D16 #15–#19）。

### 3.3 特征层：从"能表达但错"变成"能表达且对"

| 特征 | 现在 | Phase 15 之后 |
|---|---|---|
| 圆角 | 2 段折面，凹边静默失效 | OCCT `fillet_edges`，真圆弧，失败显式报错 |
| 倒角 | 静默夹紧 | OCCT `chamfer_edges`，超限显式报错 |
| 抽壳 | 导出写原体 | OCCT `shell`，导出即真抽壳（实测往返 7.98e-15） |
| 拔模 | 矩形截面只有一半 | OCCT draft（需确认 API 覆盖，见 §7） |
| 惯量 | 无 | OCCT `inertia()` |
| 曲面 | 无 NURBS 输入、无 NURBS-NURBS 求交 | OCCT 原生支持 |

### 3.4 三个"必须立刻做"的横切能力（与路线无关）

1. **导出往返一致性强制门**：每个特征组合 导出 → 独立重解析 → 比对体积/面积/拓扑，容差 1e-6 相对。P0-1 能活下来就是因为从来没比对过"导出的东西"和"内存里的东西"。
2. **干涉窄相**：任意三角网格-网格求交（BVH + 三角形对 + 深度估计）。现在只做"严格穿刺/整件包含"。
3. **自述数字改 CI 自动生成**：README/报告里的数字必须由 CI 从代码同版本生成。

---

## 4. 目标、非目标、反目标

### 目标（Phase 15 结束时必须为真）
- OCCT 后端在 `cargo test --workspace` 里编译、运行、通过
- 三个致命缺陷（圆角、抽壳导出、干涉窄相）有**可复现的修复与测试**
- 82 件总装全部能在 OCCT 后端重建，且**导出往返一致**
- 图纸最小闭环：视图 + 尺寸 + 标题栏（可下厂的最低标准）
- CATIA 实机复验通过率 ≥ 现有 81/82，且**唯一失败件被修复或明确归因**

### 非目标（本阶段不做）
- 不做 CAM/CAE 求解器
- 不做 PDM/PLM/多人协同
- 不做自由曲面造型 UI
- 不追求 NX/CATIA 的完整特征树与参数化历史
- 不重写 `.aether` DSL（保留，只扩展）

### 反目标（即使技术可行也算失败）
- **为了跑通而放宽任何断言或容差** —— 这正是本项目已经犯过的错
- **保留两套几何权威** —— 会造成"内存对、导出错"的静默不一致
- **把 OCCT 当黑盒调用而不做往返验证** —— 无法证明结果正确
- **让上层继续假装支持未实现的特征** —— `supported: false` 信封必须诚实

---

## 5. 里程碑分解

| 里程碑 | 内容 | 出口判据 | 估时 |
|---|---|---|---|
| **M15.1 后端骨架** | `aether-kernel-occt` crate；`GeometryKernelTrait` 扩展；feature gate；CI 构建 | `cargo test -p aether-kernel-occt` 通过；`--no-default-features` 仍能构建 | 3–5 天（T1+T10a+T10b1+T10b2） |
| **M15.2 调度与桥接** | `AutoKernel`；**单向** STEP 桥；fallback 原因记录 | **解析体过桥到 OCCT 后体积相对差 ≤1e-9**（桥是单向的，见 §5.1）；fallback 有结构化原因 | 3–5 天（T5 + T5.5） |
| **M15.3 致命缺陷闭合** | 真圆角、真抽壳+导出、真惯量、真倒角 | 计划 T6.5 表列的 N 条复现步骤在 OCCT 后端全部通过，且每条都有负向对照（N 由 T6.5 定，初版 7 条） | 5–8 天（T2+T3+T4+T2m+T4.5） |
| **M15.4 导出往返门** | 每特征组合的导出→重解析→比对门 | 故意注入 1 mm 几何错误时门必须失败 | 1–3 天（T6+T6.5） |
| **M15.5 干涉窄相** | 网格-网格求交 | 平板互穿 1 mm 必须检出；无干涉时必须安静 | 2–4 周 |
| **M15.6 图纸最小闭环** | HLR 视图 + 尺寸 + 标题栏 + DXF/PDF | 图纸含 ≥ N 个 DIMENSION 实体，尺寸与 3D 一致 | 4–6 周 |
| **M15.7 迁移与复验**（**已改为 Phase 15C**，见下方修订说明） | 82 件在 OCCT 重建 + CATIA 复验 + 基准重采 | 82/82 往返一致；CATIA ≥81/82；FACETED 归零 | 2–3 周（实测低估，见 15C 计划 14–22 天） |

**合计约 8–13 周**（按天估：Phase 15A **15–20 天**；15B 的 M15.5 2–4 周 + M15.6 4–6 周；15C 的 M15.7 14–22 天不在本表内）。**表里的"周"是旧口径，已被 §5.1 与 15A/15C 计划的天数取代。**

### 5.1 修订（2026-12-03，评审收口后）

可行性评审（`docs/evidence/plan_review/`）与 Lead 的结构审查（`LEAD_STRUCTURAL_FINDINGS.md`）推翻了初稿的三条前提，里程碑据此收敛：

| 初稿 | 实测 | 修订 |
|---|---|---|
| M15.7 在本阶段做 82 件迁移 | 装配构建器**不经过** `GeometryKernelTrait`（`grep HybridGeometryKernel crates/aether-app/src/` = 0），机制是 9 个自由函数构造入口 + 48 处 `BRepSolid`；且会撞 `NotOne(n)`、`union(a,a)` 报错、`exact_brep_parts` 归零、6 个测试 + 2 个 fixture 返工 | **M15.7 整段移到 Phase 15C**（机制与估时见 15C 计划，14–22 天） |
| M15.3 的复现步骤"换后端即通过"（原稿写"6 个"，但代码里没有编号清单） | 若 `AutoKernel` 是"解析优先"，解析 `apply_fillet` 会成功（2 段折面），永远不触发 OCCT → 缺陷不会闭合 | **契约 D16 按能力路由**：圆角/倒角/抽壳/惯量/水密**OCCT-first** |
| M15.2 的桥"双向" | OCCT → 解析的 STEP 往返**静默返回空实体**（volume=0/faces=0，`R4_bridge.log`） | **契约 D9：桥单向**；OCCT 体的网格/元数据走 `cadrum::Solid::mesh` |

**收敛后的 Phase 15A 范围**：M15.1 + M15.2 + M15.3 + M15.4 = **15–20 天**（计划里 14 个任务，含 T4.5 临时逻辑替换、T5.5 内核接管、T6.5 断言归属、T10b1/T10b2 feature 与 CI 拆分——都是初稿遗漏的）。M15.5/M15.6 仍属 Phase 15B，M15.7 属 Phase 15C。

---

## 6. 风险与缓解

| 风险 | 概率 | 影响 | 缓解 |
|---|---|---|---|
| **绑定项目停止维护**（单人项目） | 中 | 致命 | ①把 OCCT 调用集中在 `aether-kernel-occt` 一个 crate 内，接口面控制在 ~20 个函数；②写 ADR 记录"若需换绑定，只改这一个 crate"；③在 CI 里锁定 `cadrum` 版本，不自动升级 |
| 首次构建要下载 37 MiB 压缩包并解压 473 MB 预编译 OCCT（不预置 `OCCT_ROOT` 时约 24 min） | 高 | 中 | 预置 `OCCT_ROOT` 后 1m54s（契约 D13）；CI 用 `CADRUM_PREBUILT_URL` 或缓存解压目录；提供 `--no-default-features` 的纯解析构建给快速迭代 |
| **commit 余量波动（实测 1.8–8.9 GB）导致 OOM** | 高 | 高 | 所有 cargo 命令 `-j 1`、同一时刻最多 3 个 cargo 进程；CI 显式设置；文档写为 Global Constraint |
| 跨后端桥丢几何 | 中 | 高 | M15.2 的出口判据是"解析体过桥到 OCCT 后体积相对差 ≤1e-9"（桥单向，见 §5.1） |
| 上层大量依赖 `BRepSolid` 类型 | 高 | 中 | 每个句柄在自己的后端里是权威（D10/D16）；解析体的网格仍由 `BRepSolid` 生成，OCCT 体的网格由 `cadrum::Solid::mesh` 生成（D9） |
| 拔模/PMI/装配 API 覆盖不足 | 中 | 中 | 每个里程碑开工前先用探针验证该 API 存在且行为正确（本设计的 §2.2 就是范例） |
| 迁移 82 件时发现 OCCT 建不出某些形状 | 中 | 中 | M15.7 允许部分零件保留解析后端，但**必须显式标注**并记录原因，不允许静默回退 |

---

## 7. 已定的接口契约（原为待确认项，现已由可行性审查确定）

> 完整决策记录见 `docs/evidence/T15.0b_contract.md`（**v2，D1–D16**），每一项都有实测依据；实测日志在同目录 `plan_review/`。摘要：

**后端形态**

1. **句柄表必须是 `Mutex<HashMap<u64, Solid>>`**。`cadrum::Solid` 是 `Send` 但**不是 `Sync`**（`cxx::UniquePtr` 内含 `*const cxx::void`），而 `GeometryKernelTrait: Send + Sync`；`RefCell` 方案编译不过（E0277）。因 cadrum 的操作消费 self，必须用 `Mutex` 的 `remove → 执行 → insert` 模式。
2. **`Face` 没有 `Clone`；`Edge::clone()` 是深拷贝**，克隆出的边对原 solid 是 foreign edge，`fillet_edges` 会报 `"MakeFillet did not complete"` → 边/面只能在同一次 `iter_*` 借用内直接传给操作。
3. **`AutoKernel` 是唯一句柄分配者**（`HashMap<u64, BackendRef>`）：解析与 OCCT 都从 1 开始分配 `u64`，混用会静默取错实体。
4. **导出/读入必须进 trait**：`write_step(handle) -> Vec<u8>` / `read_step(bytes) -> handle`（默认 `Err`）。否则"OCCT 是导出权威"无法兑现，导出往返门也没有接口可调。
5. **`fallbacks()` 返回 `Vec<FallbackRecord>`**，记录 `{feature, from, to, reason: Unsupported|BackendError|DegradedResult}`。

**几何语义**

6. **布尔 DNF 编码**：subtract `[1,-2,0]`、**intersect `[1,2,0]`**、**union `[1,0,2,0]`**（初稿把 union 写成 intersect，会静默污染 34 处 union）。**默认走 `build_vec()`**：不相交并集在 `build()` 上是 `Err NotOne(n)`、`build_vec()` 是 `Ok len=n`；`len != 1` 必须结构化报错，不得取第一个；`union(a,a)` 直接 `Err`。
7. **`apply_shell` 恒为向内**（传 `-thickness.abs()`）。且"封闭盒必 Err"是错的：**10 mm 立方体 `-0.5` 成功（271）、100×80×50 盒 `-2` 成功（64384）**，只有几何塌陷（如 100×80×50 的 `-30`）才 `Err`。实现必须加"体积必须显著变化"的不变量（开顶盒 `-40` 会 `Ok` 且体积不变）。
8. **`inertia()` 关于世界原点、单位密度**（含平行轴项），不是质心惯量；测试必须含平移过的盒子。
9. **`is_watertight` 只能是 `sew` 单壳代理**（cadrum 无 `BRepCheck`/壳数，无法拆壳）→ 多壳假阴性、自交假阳性；真门禁是**导出往返体积一致（1e-9）+ STEP 里不允许 `FACETED_BREP`**。
10. **`extrude_polygon(draft != 0)` 在 OCCT 后端必须显式 `Err`**（cadrum 全无 draft），由路由保证落到解析后端。
11. **桥是单向的**：解析→OCCT 走 STEP（实测 `2.9e-16`/`6.0e-12`）；OCCT→解析不可行（静默空实体）。OCCT 体的网格/元数据必须由 `Solid::mesh` + `Face/Edge` 遍历生成，`dist_to_intersection`/`provenance_feature`/`is_inner_cavity` 是显式占位。

**选择器与路由**

12. **语义选择器有 12 个变体，OCCT 实现 11 个**（初稿写"11 变体/实现 10"）；`FromFeature` 显式 `Err`；`Vertices` 域无原生支持；`EdgeParallel` 圆边、`NormalParallel` 曲面返 `Err` 而不是 `false`。
13. **id 是 `TopoShape` 裸地址（u64）**：同一构造两次不同、`clone` 全变、`clean()` 在 fillet 结果上会重编号 → id 只在"同一 solid 实例同一版本"内有效；`u64 → u32` 必须**重映射**不得截断。
14. **`AutoKernel` 按能力路由，不是解析优先**：图元/布尔/扫掠/变换走解析 fast path；**圆角/倒角/抽壳/惯量/水密/导出 OCCT-first**，失败才回退解析（回退要记录原因）。否则解析的 2 段折面圆角会一直"成功"，OCCT 永远不被调用。
15. **后端选择是显式 opt-in**（feature `occt` 默认关闭）：既有 178 个测试在默认构建下必须全绿、一字不改；OCCT 路径另有一套测试与断言归属表。

**环境**

16. **冷构建预置 `OCCT_ROOT`**（压缩包 37 MiB、解压后 473 MB；预置后 1m54s，不预置则从 GitHub 拉并解压 ≈24 min）。实际链接 **OCCT 8.0.1**。`CC/CXX/INCLUDE/LIB` 不需要设置（`cc` crate 自行定位 MSVC），**不需要 VS dev shell**。

### 仍然开放的商业决策
- **OCCT 本体是 LGPL-2.1**（`cadrum` 绑定是 MIT，但静态链接的 OCCT 不是）。若本项目要闭源商业分发，需法务确认 OCCT 的 LGPL 例外条款。**这是商业决策，不是技术决策。**
- `cadrum` 是单人维护的年轻项目（2026-03 起）。缓解：全部 OCCT 调用集中在 `aether-kernel-occt` 一个 crate（接口面约 20 个函数），并 `cadrum = "=0.9.2"` 精确 pin。

---

## 8. 留给执行者的自由度

- 每个里程碑内部的模块划分由执行者决定
- ~~`AutoKernel` 的调度策略（哪些特征走 fast path）由执行者按实测性能决定~~ → **已由契约 D16 固定为"按能力路由"**（圆角/倒角/抽壳/惯量/水密/导出 OCCT-first，其余解析-first）。执行者可以调整**具体阈值**，但不能把某个 OCCT-first 的能力改成解析-first；每次回退仍必须记录原因
- ~~迁移顺序（哪个总装先迁）由执行者决定~~ → **82 件迁移已移到 Phase 15C**，顺序在那里定

---

## 9. 与既有资产的关系

**保留**：`GeometryKernelTrait` 抽象、`.aether` DSL 与求值器、MCP 24 工具面（`supported`/`source` 信封）、HTTP + 二进制网格 IPC、React 工作台、语义锚点、CATIA 复验脚本与崩溃安全监管器、178+58+51 测试与三 job CI、`docs/evidence/` 证据体系。

**降级**：`aether-kernel` 的 BSP 布尔与自研 STEP 写出 → 从"权威"降为"fast path + 网格/分析"。

**退役**：自研的圆角/抽壳/图纸路径（被 OCCT 取代），但保留其测试作为回归对照。

**新增**：`aether-kernel-occt`、导出往返门、干涉窄相、图纸生成器。
