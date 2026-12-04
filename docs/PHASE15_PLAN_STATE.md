# Phase 15 计划现状（一页纸）

> **日期**：2026-12-03
> **用途**：回答"整个计划现在到底长什么样、为什么这么定、下一步做什么"。
> **权威文件**：契约 `docs/evidence/T15.0b_contract.md`（v2, D1–D16）· 计划 `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md`（v2）· 规格 `docs/superpowers/specs/2026-12-03-phase15-industrial-kernel-design.md`
> **证据**：`docs/evidence/plan_review/`（4 份评审 + 12 份实测日志）
> **交接**：`docs/PHASE15_HANDOVER.md`（给下一个对话的 Lead：执行协议 + 14 个可直接派发的 subagent 提示词 + 验收清单）

---

## 1. 一句话

**Phase 15A 只做"世界 1"——DSL / MCP / HTTP 这条经过 `GeometryKernelTrait` 的路径——把圆角、倒角、抽壳、惯量、水密判定、导出这六件事换成 OCCT 权威；82 件装配（世界 2）整体移到 Phase 15C。** 产品默认行为不变（feature `occt` 默认关闭），既有 178 个测试必须一字不改地全绿。

---

## 2. 为什么是这个范围（三条实测，不是判断）

1. **三个致命缺陷全部在世界 1。** `chassis.rs` / `turbofan_engine.rs` 里 `apply_fillet`/`apply_shell` 出现 **0 次**；`porsche911.rs` 各 1 次。而缺陷复现在 `crates/aether-app/tests/capability_boundary_eval.rs` 里——那是**解析内核的白盒测试**（17 处 `get_solid`、`exact_brep` 面数断言；文件里是 1 个 `#[test]` / 16 个标签，没有编号的"6 步"清单，所以 T6.5 会把它落成一张 7 行表）。
2. **世界 2 的迁移机制在 v1 计划里是错的。** 三个装配构建器**不经过** `GeometryKernelTrait`（`grep HybridGeometryKernel crates/aether-app/src/` = 0），它们直接调 `make_box_brep` / `boolean_brep_fast` / `revolve_profile_brep` 等 9 个自由函数并返回 `BRepSolid`。要迁移就得改这 9 个入口 + 48 处 `BRepSolid` 引用，还要处理不相交并集 `Err NotOne(n)`、`union(a,a)` 报错、`exact_brep_parts` 语义归零、6 个测试文件 + 2 个 fixture 返工。
3. **世界 2 的价值被高估。** 迁移能换来的主要是"7 件 `FACETED_BREP` 转正"（`R4`/审计已把这些诚实地标成 faceted），而不是三个致命缺陷。

---

## 3. 五个必须知道的硬事实（都会直接改代码写法）

| # | 事实 | 来源 | 影响 |
|---|---|---|---|
| 1 | **路由方向必须反过来**：解析 `apply_fillet` 会"成功"（2 段折面），所以"解析优先"永远不会触发 OCCT | `capability_boundary_eval.rs` T2.1 自述 | 契约 **D16 按能力路由**：圆角/倒角/抽壳/惯量/水密/导出 OCCT-first |
| 2 | **桥是单向的**：解析→OCCT `2.9e-16`/`6.0e-12`；OCCT→解析**静默返回空实体** | `R4_bridge.log` | 契约 **D9**：OCCT 体的网格/元数据必须走 `Solid::mesh` |
| 3 | **布尔不能只用 `build()`**：不相交并集 `Err NotOne(n)`；`union(a,a)` 直接 `Err` | `R2_boolean.log` | 契约 **D3**：默认 `build_vec()`，`len != 1` 结构化报错 |
| 4 | **id 是堆地址**：同一构造两次不同、`clone` 全变、`clean()` 在 fillet 结果上重编号 | `R3_ids.log` | 契约 **D7**：id 只在同一实例同一版本内有效；`u64→u32` 必须重映射 |
| 5 | **冷构建要预置 `OCCT_ROOT`**：预置 1m54s；不预置则下载 37 MiB 压缩包 + 解压 473 MB ≈24 min（慢，不是挂） | `R1_attempt*.log`/`R1b_download.log` | 契约 **D13**；CI 用 `CADRUM_PREBUILT_URL` 或缓存解压目录 |

---

## 4. Phase 15A 的任务与波次（14 个任务，15–20 天）

| 波次 | 任务 | 交付 |
|---|---|---|
| 1 | **T1** | `aether-kernel-occt` crate + 句柄表 + 图元 + id 映射 + trait 扩展（6 个新方法）+ **OCCT 的 `solid_metrics` 全量实现** + `mirror_solid`/`translate_solid` + 冷构建配方 |
| 2 | **T2 ∥ T3 ∥ T4**（批 1） | 布尔/IO/水密边界 ∥ 圆角/倒角/抽壳 ∥ 选择器（11 谓词 + `resolve_edges`） |
| 2 | **T2m ∥ T10a**（批 2） | 网格/元数据/`export_snapshot` ∥ crate 内 feature gate |
| 2c | **T4.5** | 把 T3 的临时取边逻辑换成 T4 的真选择器（否则临时逻辑会永久留在生产路径） |
| 3 | **T5** | `AutoKernel`：句柄命名空间 + **20 行路由矩阵** + 单向桥 + fallback 记录 |
| 3.5 | **T10b1** | feature 声明与四级传播 + 依赖 optional + `AutoKernel` 的 `#[cfg]` 门 |
| 4 | **T5.5 ∥ T6** | 内核接管（mcp/app 的 8 个 `active_solid` 消费点）∥ 导出往返门（1e-9） |
| 5 | **T6.5 ∥ T10b2** | 断言归属表 + OCCT 能力评估（7 行复现表）∥ 纯解析构建 + CI |
| 6 | **T11** | 全量门禁（默认 178 既有 + `--features occt` 两套）+ 报告（Lead 亲做） |

**v1 里被删掉/改掉的**：T7/T8/T9（82 件迁移 → 15C）、"AutoKernel 先试解析"（→ D16 反转为句柄归属 + 按能力路由）、"OCCT 体回填 BRepSolid"（→ D9 单向桥）、"T10 的 `--no-default-features` 验收"（→ 拆 T10a/T10b1/T10b2，因为只关自己的 default features 不会关依赖边的）、"T3 临时取边无人替换"（→ 补 T4.5）。

## 5. 明确不在本阶段的（避免误解为"漏了"）

| 项 | 归属 | 为什么 |
|---|---|---|
| 82 件装配迁移 + CATIA 复验 + 基准重采（原 M15.7） | **Phase 15C**（14–22 天，机制已重写） | 见 §2 |
| 干涉窄相（M15.5） | Phase 15B / TB1 | 与内核替换无关 |
| 图纸最小闭环（M15.6） | Phase 15B / TB2 | 同上；`write_multiview_png` 只能当预览（无尺寸/标题栏/HLR） |
| 拔模、变半径圆角、真水密（`BRepCheck`）、壳数、面-边邻接 | 需要本地 fork cadrum 加 FFI（约 15–40 行 C++/项），但要动 C++ 工具链 | 契约 D8/D6 已给出诚实降级路径 |
| 装配级 STEP 的命名/层级 | 保留解析 writer | cadrum 只写一个 `COMPOUND`、产品名硬编码（`CADRUM_API_SURVEY.md` §2.10） |

---

## 6. 开工前还欠什么（诚实清单）

1. **估时未经验证**：15–20 天是按"T1 建 crate + 20 个 trait 方法骨架、T5 的 20 行路由矩阵最难"推的；T1 完成后 Lead 重估一次。
2. **CI（ubuntu）未实跑**：`OCCT_ROOT` 缓存方案写了，但没验证过。
3. **`EdgeConvexity` 的实现方式未定**：T4 开工第一天二选一（显式 `Err` 或反查邻面 + `contains` 探针），必须写进 `T4.log`。
4. **T3 的临时取边逻辑**：由 **T4.5** 负责替换（出口判据 = `grep TEMP-SELECTOR|longest_top_edge_id` 无输出 + 双 selector 测试通过）。
5. **`T5.5` 的 8 个 `active_solid` 消费点尚未逐点判定**"OCCT 能不能做"——这是 T5.5 的第一件事。

---

## 7. 两个商业决策（与代码无关，但会阻塞分发）

- **OCCT 本体是 LGPL-2.1**（`cadrum` 绑定是 MIT，静态链接的 OCCT 不是）。闭源商业分发需法务确认 LGPL 例外条款。
- `cadrum` 是单人维护的年轻项目。缓解：全部 OCCT 调用集中在 `aether-kernel-occt` 一个 crate（接口面约 20 个函数）、`=0.9.2` 精确 pin、ADR 记录"换绑定只改这一个 crate"。
