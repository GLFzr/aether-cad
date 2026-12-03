# AETHER-CAD 阶段结论汇总（暂停点）

> **日期**：2026-12-03
> **状态**：Phase 9–14 已完成；Phase 15 设计已定、执行计划已写；**计划可行性审查进行中，已发现 3 处阻塞性缺陷，计划需修订后方可执行**。
> **本次暂停原因**：用户要求暂停。下一轮从"修订 Phase 15A 计划"继续。

---

## 一、这个程序现在是什么（结论来自两名无记忆独立代理）

两名互不知情、各自从零读代码并自建探针的子代理，在核心判断上完全收敛：

**结论：不是成熟的工业 CAD 系统，是 TRL 4–5 的原型。** 它的真实身份是 **"参数化棱柱/回转体单件建模器 + 诚实的 AP242 STEP 导出 + 若干可信的分析工具"**。

- 工业成熟度审计：*"离可被工程公司采用的距离不是打磨不够，而是内核能力边界本身"*
- 工业建模考试（GBX-45 行星减速机箱体）：**C−**，10 维度通过 2、部分 4、失败 4
- 按设计办公室工时折算：能覆盖 **5%–10%**；可交付图纸链条覆盖 **0%**

### 它真的能做（第三方探针实测，不是自述）

| 能力 | 实测 |
|---|---|
| 解析布尔体积精度 | 真实减速机壳体 V=3,170,530.926 mm³，与手工解析链差 **182 mm³（5.7×10⁻⁵）** |
| 多轴斜孔 | 20° 斜孔 ΔV 误差 **0.07%** |
| 过盈校核 | 注入 0.5 mm 单边过盈，交集体积 **1,234.646 mm³** 与解析逐位一致 |
| STEP 表示诚实 | **75/82 真解析 `MANIFOLD_SOLID_BREP`**（7,352 PCURVE），**7/82 如实标注 `FACETED_BREP`** |
| 确定性 | **82/82 件 STEP 跨独立进程字节级一致** |
| CATIA 实机 | **81/82 通过**；chassis 最大偏差 **0.0019%** |
| 工程门禁 | **178 Rust + 58 前端 + 51 Python 测试**；fmt/clippy 干净；三 job CI |

### 它做不到（这就是换内核的理由）

| 缺陷 | 实测 | 严重度 |
|---|---|---|
| 圆角 | `arc_steps=2`，2 段折面，R6 偏差 **0.457 mm**，G1 断 22.5°；凹边圆角**静默 no-op** | 致命 |
| 抽壳导出 | 内存 49,792 mm³ → STEP **400,000 mm³（8×）**，仍标 `MANIFOLD_SOLID_BREP` | 致命（**已修**） |
| 干涉检测 | 平板互穿 1 mm 与 50 mm 均**检不出** | 致命 |
| 顺序布尔 | 40 孔 **39.3 s**，200 孔不可行 | 高 |
| 图纸 | 96 LINE + 4 CIRCLE，**0 DIMENSION** | 高 |
| 惯量 | `grep -r inertia` = **0** | 高 |
| 曲面 | 零球/锥/环面图元、零 NURBS 输入、零 NURBS-NURBS 求交 | 致命 |
| 装配 | 库里有 7 种配合，**产品面零入口** | 高 |

**已修复的一项**：抽壳导出写原体（`tessellator.rs:326` 继承父体 `exact_brep`）。已改为不继承，新增 `shell_export_honesty.rs`（3 测试），并验证它在未修复代码上必失败（`carries 6 faces, which is the un-shelled parent block, not the shell (11 faces)`）。

---

## 二、路线决策：A —— 换内核，接 OCCT，保留上层

用户在三选项中选择 A。理由（审计 + 实测支撑）：

- 自研内核能精确处理的只有 **4 类解析求交**；工业内核门槛是鲁棒性长尾（近似共面、退化边、极小面、自交、非流形），需百万行级代码与几十年缺陷库
- 真滚球圆角**实现过又因破坏水密被回退**，团队已评估并放弃
- 抽壳/镜像/型腔穿孔三类导出缺陷是"没有统一拓扑/容差模型"的**同类症状**

**保留**：`GeometryKernelTrait`、`.aether` DSL、MCP 24 工具、HTTP+二进制网格 IPC、React 工作台、语义锚点、CATIA 复验链、全部测试与证据体系。
**降级**：`aether-kernel` 从权威降为"解析 fast path + 网格/只读分析"。

---

## 三、地基可行性：已用真实构建与探针验证（不是假设）

写计划前先验证了地基，因为有两个事实会让计划变成空话：

### 3.1 绑定选型被环境倒逼

| 检查 | 结果 |
|---|---|
| `cmake` / `ninja` / `cl` | **全部缺失** |
| commit 余量 | **1.8 GB**（编译 110 万行 C++ 必 OOM） |
| `opencascade-rs`（主流绑定） | 需 cmake + C++ 工具链 → **本机建不起来**；LGPL-2.1 |
| **`cadrum 0.9.2`** | **MIT 许可**、下载**预编译静态 OCCT**、无需 C++ 工具链 → **本机构建成功 18m24s** |

**选 `cadrum`**。已知风险：单人维护的年轻项目（2026-03 起，16k 下载），缓解措施是"把全部 OCCT 调用关在一个 crate 内，接口面约 20 个函数"。

### 3.2 OCCT 侧闭合了审计列出的全部致命缺口（`docs/evidence/T15.0_occt_feasibility.log`）

| 探针 | 结果 |
|---|---|
| 圆角 | **真圆弧**：L=80 边 r6 切除 618.05 mm³，与解析解 `L(r²−πr²/4)` **完全一致** |
| 抽壳 STEP 往返 | 误差 **7.98e-15**（P0-1 缺陷在 OCCT 路径上不存在） |
| 惯量 | `inertia()` 与解析解误差 **2e-16** |
| 布尔 | 误差 **1.47e-16** |
| 性能 | 40 顺序孔 **194.76 ms**（自研 39.3 s）→ **202×** |
| STEP | `MANIFOLD_SOLID_BREP` + `PCURVE`，无 `FACETED_BREP`，往返 2.9e-16 |
| 确定性 | 两次运行 **bit-identical** |

探针里我最初报了三个"错误"（cone 12.5%、抽壳 8%、圆角 20%），核对后发现**全是我的算式写错**，OCCT 是对的。这条也写进证据——它正是这个项目最容易犯的错：把"看起来错了"当成"真的错了"。

### 3.3 两个约束改变了任务边界

- `cadrum` **无 draft（拔模）API** → 需自包 `BRepOffsetAPI_MakeDraft`，或推迟
- 圆角**只支持单一半径** → 变半径需自写 FFI，本阶段不做

---

## 四、已交付的两份文档

| 文档 | 内容 |
|---|---|
| `docs/superpowers/specs/2026-12-03-phase15-industrial-kernel-design.md` | Phase 15 设计：意图、为什么必须换、架构与表示桥接、M15.1–M15.7 里程碑（约 4–6 人月）、风险登记、4 个待确认项 |
| `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md` | Phase 15A 执行计划：7 个 TDD 任务 + Global Constraints + 5 条 Review Focus |
| `docs/evidence/T15.0_occt_feasibility.log` | 上述 OCCT 实测原始输出 |

---

## 五、计划审查：已发现 3 处阻塞性缺陷（**计划必须修订**）

审查代理还在写完整报告，但两份编译验证日志已经暴露出硬问题。**这三条都会让 Task 1–3 直接写不出来。**

### 阻塞 1：`cadrum::Solid` 不是 `Sync`，而 `GeometryKernelTrait: Send + Sync`

```
error[E0277]: `*const cxx::void` cannot be shared between threads safely
  --> within `UniquePtr<TopoDS_Solid>` within `cadrum::Solid`
  = required by a bound in `GeometryKernelTrait`: trait GeometryKernelTrait: Send + Sync
```

计划里 `OcctKernel { solids: RefCell<Vec<Solid>> }` 并 `impl GeometryKernelTrait for OcctKernel` **编译不过**。

可行的修法（需在修订计划时选定）：
1. **actor 化**：`Solid` 只活在专用工作线程，`OcctKernel` 只持 `Sender/Receiver`（`Send + Sync`）——最安全，但所有 OCCT 调用串行化
2. **`unsafe impl Send + Sync`** 加内部 `Mutex` 串行化——代码最少，但需要论证 OCCT 线程安全
3. **放宽 trait 到 `Send`**——需先确认所有使用点（`Arc<Mutex<dyn …>>` 只需 `T: Send`），改动面可能很大

### 阻塞 2：`Solid::boolean(...)` 返回 `Boolean<Solid>`，不是 `Solid`

```
expected `Solid`, found `Boolean<Solid>`
```

计划 Task 2 的写法需明确加 `.build()` / `.build_vec()`。

### 阻塞 3：现有 trait 的 `apply_fillet` / `apply_shell` 签名与计划假设**完全不同**

```
fn apply_fillet(&self, base_handle: u64, selector: &SemanticSelectorContract,
                radius_mm: f64, feature_tag: &str)
    -> Result<(u64, Option<SelfHealingWarningContract>), String>;
fn apply_shell(&self, base_handle: u64, open_faces: &SemanticSelectorContract,
               thickness_mm: f64, feature_tag: &str) -> Result<u64, String>;
```

即：
- 它们收的是 **`&SemanticSelectorContract`**，不是边/面的句柄
- `apply_fillet` 返回 **`(u64, Option<Warning>)`**，不是 `u64`

**影响**：计划里所有 `k.apply_fillet(cube, edge, 6.0, "f6")` 形式的测试与实现都错。更关键的是——**OCCT 后端必须实现"语义选择器 → 具体 OCCT 边/面"的映射**（`NormalParallel`、`AxisExtreme`、`WithinSphere`、`SurfaceKind`、`EdgeConvexity`、`FromFeature`…）。**这是一个计划里完全没有的、独立的任务**，而且是 OCCT 接入能否落地的核心难点之一。

---

## 六、下一步（下一轮从这里继续）

1. **等审查代理给出完整 `PLAN_REVIEW.md`**（它还在跑），拿到 API 逐条核对表与修订后的任务表
2. **据此重写 Phase 15A 计划**，至少要做：
   - 决定 `Send + Sync` 的处理方案（actor / unsafe impl / 放宽 trait），并写进设计文档的架构一节
   - 补一个**新任务：`SemanticSelectorContract` → OCCT 拓扑映射**，并把它排在圆角/抽壳任务之前
   - 修正所有 `boolean(...)` 需 `.build()`、`apply_fillet` 返回元组、`apply_shell` 收选择器等签名
   - 把 Task 6（`chassis.rs` 33 个零件迁移）拆成多任务
   - 补 CI 相关任务（18 分钟构建缓存、`--no-default-features` 纯解析路径、feature gate）
3. **然后把计划改成 subagent-driven 格式**（用户已明确要求）：
   - 任务总表（ID / 交付物 / 写作用域 / 依赖 / 波次 / 验收）
   - 依赖图与波次（注意：Task 1–3 共享 `aether-kernel-occt/src/lib.rs`，**不能并行**；真实并行点在于把 crate 按模块拆开后 A2/A3 并行，以及独立的干涉窄相/图纸线）
   - 每个任务的完整 brief（可复制给子代理）+ 每个任务后的 fresh reviewer brief
   - 执行协议（worktree/分支/提交/证据/停损/反造假）
   - Lead 的合并与集成职责

---

## 七、诚实的不确定项

- 审查代理的完整报告未出（只有两份编译日志），`PLAN_REVIEW.md` 尚不存在
- **OCCT 本体是 LGPL-2.1**（`cadrum` 绑定是 MIT，但它静态链接的 OCCT 不是）。若闭源商业分发，需法务确认 OCCT 例外条款——这是商业决策
- `cadrum` 是单人维护的年轻项目，长期维护风险未消除
- 图纸（M15.6）需自建 DXF/SVG 生成器，`cadrum` 的 `write_multiview_png` 是位图不是矢量图纸
- Phase 15A 的 Task 6（chassis 迁移）估时最不可靠
