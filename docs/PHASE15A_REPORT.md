# Phase 15A 交付报告 — OCCT 内核接入（世界 1：DSL/MCP/HTTP 路径）

> **日期**：2026-12-05
> **基准**：`master @ 8cb8fc7`（Phase 15A 起点）→ **`master @ 66b2a3a`**（本报告快照，含收尾修复）
> **执行方式**：Lead + 14 个实现子代理 + 12 个独立审查子代理（每个任务一个全新审查者，互不参与实现）
> **权威文件**：契约 `docs/evidence/T15.0b_contract.md`（D1–D16）· 计划 `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md`（v2）
> **门禁证据**：`docs/evidence/T11.log` + `docs/evidence/T11_final_gates.log`
> **工作档案**：`docs/PHASE15A_WORK_ARCHIVE.md`（计划内/计划外全量汇总、7 条契约勘误、7 条深层缺陷、6 条自引入缺陷、数字账本、提交与证据索引）

---

## 0. 一句话结论

**Phase 15A 按契约与计划完成**：OCCT 已成为"解析后端做不好或做不了"的六件事的权威后端
（**真圆角、真倒角、真抽壳、真惯量、诚实的水密判定、导出权威**），并建立了**导出往返一致性门禁**。
**产品默认行为一字未改**（feature `occt` 默认关闭；既有 178 个测试按**测试名**核对一个不少、全部全绿），
`--features occt` 下产品路径（MCP / HTTP / DSL）**真的走** `AutoKernel`，新增测试全绿。

**但必须诚实说明两件事**：

1. **产品路径的分流仍然是"按能力路由"而不是"全部走 OCCT"**：只有圆角/倒角/抽壳/指标/水密/导出
   这六件事由 OCCT 权威；图元/布尔/扫掠仍走解析 fast path（契约 D16 的设计）。
2. **仍有未闭合的能力边界**：OCCT 模式下 5 项**解析专属**能力（精确剖面 / G0–G2 连续性 / 曲率 /
   SDF 晶格 / IGES+HLR）按设计显式 `tool_unsupported`（缺陷 P1，需要给 `AutoKernel` 加只读诊断接口
   才能解）；OCCT 倒角对个别桥接阀体仍因几何限制返回 `Err`（D 条）；**CI 从未在 ubuntu 上实跑**。

（原 §5 的 C「带孔体默认圆角回退解析」与 A「桥接体塌陷抽壳漏检」两条，已在收尾阶段**修复**，
见 §5 表与 `docs/evidence/T11.log` §9。）

---

## 1. 最终门禁结果（`docs/evidence/T11_final_gates.log`）

| # | 门禁 | 结果 |
|---|---|---|
| 1 | `cargo fmt --all -- --check` | ✅ EXIT=0 |
| 2 | `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | ✅ EXIT=0（0 warning） |
| 3 | `cargo clippy ... --features occt -- -D warnings`（4 个相关 crate） | ✅ EXIT=0 |
| 4 | `cargo test -j 1 --workspace`（默认 = 解析后端） | ✅ **241 passed / 0 failed**（46 套件） |
| 5 | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt` | ✅ **188 passed / 0 failed**（32 套件） |
| 6 | `cargo test -j 1 -p aether-mcp --features occt` | ✅ **25 passed / 0 failed** |
| 7 | 既有 178 按**测试名**核对 | ✅ baseline 178 个名字在当前集合里 **missing = 0**，新增恰好 **63** |
| 8 | 82 件三总装重建 | ✅ 三个 **exit 0**；`FACETED_BREP` 仍 **7/82**（chassis 2 + turbofan 3 + porsche 2） |
| 9 | 默认构建不拉 OCCT | ✅ `cargo tree -p aether-app` 里 `cadrum` = **0**；`--features occt` = 1 |

证据：`docs/evidence/T11_final_gates.log`（最终树、确定性重跑）。

`catia_volume_regression::catia_volume_baseline_gate`（断言 `EXPECTED_EXACT_PARTS=75` / `EXPECTED_FACETED_PARTS=7` / `75+7=82`）在门禁 4 中通过。

---

## 2. 交付了什么

### 2.1 新 crate：`crates/aether-kernel-occt`（约 6.5k 行 + 测试）

| 模块 | 内容 |
|---|---|
| `primitives.rs` | `create_box`（含退化输入显式 `Err`）、`create_cylinder`（`center` = **底面圆心**，与解析内核一致）、`mirror_solid`、`translate_solid` |
| `topology.rs` | `u64 → u32` **稠密 1 基映射**（`FaceIndex`/`EdgeIndex`，不截断），selector/metadata/snapshot 共用 |
| `metrics.rs` | `solid_metrics` 全量（volume/area/centroid/bbox/**inertia**/watertight）+ 面/边元数据 |
| `features.rs` | 真圆弧 `fillet_edges`、真 `chamfer_edges`、向内 `shell`（`-thickness.abs()` + no-op/塌陷不变量）+ **fillet/chamfer 结果量值不变量** |
| `selector.rs` | 11 个谓词 + `resolve_edges`；`EdgeConvexity` 走**双探针推导**；`FromFeature`/`Vertices`/曲面 `NormalParallel`/圆弧 `EdgeParallel` 显式 `Err` |
| `boolean.rs` | 一律 `build_vec()`；`len 0/1/n` 三分支结构化错误；重复实体兜底 |
| `io.rs` | `write_step` / `read_step`（**拒绝空 `Vec` 与 `len>1`**） |
| `mesh.rs` | `Mesh → TessellatedSolidContract`，`edge_polylines` 用**跨后端一致的 stride-7** 布局 |

**`cadrum = "=0.9.2"` 精确 pin，未启用 `source` feature，默认 feature 下 OCCT 不链接。**

### 2.2 trait 扩展（`crates/aether-contracts/src/lib.rs`）

新增 `SolidMetricsContract`（`inertia_world_origin_unit_density: Option<[[f64;3];3]>`，**`None` 表示不可用、不许全零矩阵冒充**）
与 6 个带默认 `Err` 的 trait 方法：`solid_metrics` / `solid_mesh` / `face_metadata` / `edge_metadata` / `write_step` / `read_step`。

### 2.3 `AutoKernel`（`crates/aether-kernel/src/auto_kernel.rs`）

- **D10 唯一句柄分配者**：对 trait 只返回自己的 id，内部映射 `BackendRef::{Analytic, Occt}`。
- **D16 20 行路由矩阵**：解析优先（图元/布尔/扫掠）、**OCCT-first**（圆角/倒角/抽壳）、跟随句柄（指标/网格/元数据/导出/选择器/变换）、`read_step` 先解析后 OCCT。
- **R1/R2/R3**：任一 OCCT 操作数 → 全操作 OCCT；OCCT 句柄失败不回桥；跨后端必记 `FallbackRecord`（`read_step` 例外）。
- **D9 单向桥**：解析体 `write_step` → **`self.occt.read_step`**（`aether-kernel` 不依赖 cadrum）；实测桥误差 **8.678e-16**。
- **D3.3 两层分工**：`AutoKernel` 先做 bbox+volume 去重（`union(a,a)` 正常返回 base、不报错），`OcctKernel` 只兜底报错。
- **D15 自愈**：OCCT 失败且 base 是解析句柄 → 回退解析自愈并透传 `Some(warning)`；实测 `fallback_value_mm = 48.013683593750`（与契约推算 48.02 差 **0.013%**）。

### 2.4 产品路径接管（T5.5）

`McpWorkspaceState.kernel` 在 `--features occt` 下换成 `AutoKernel`；8 个 `active_solid` 消费点
（`tools.rs:531/679/753/862/1106/1196/1251/1476`）全部改走 trait 窄接口 `SolidView`；
STEP 导出改走 `kernel.write_step`。
**smoke 实测**：`/api/evaluate → /api/snapshot/1/binary → /api/export/stp` 全链路，
`backend_of == Occt`、mesh 7696 B / 168 顶点 / 148 三角、STEP 29945 B 含 `MANIFOLD_SOLID_BREP`。
5 项解析专属能力显式 `tool_unsupported`（**无静默空**）。

### 2.5 导出往返门（T6）

- 6 特征组合：`box / box-bore / box-shell / box-fillet / box-chamfer / box-shell-fillet`，
  往返相对差最大 **8.308e-11**（要求 < **1e-9**）。
- **负向对照**：把抽壳件的 STEP 换成抽壳前父体 → 相对差 **7.033419** 被抓（复现真实事故 P0-1）。
- `FACETED_BREP` 白名单本阶段为**空清单** `{"entries": []}`。

### 2.6 CI（T10b2）

`.github/workflows/ci.yml` 纯插入 135 行 / 0 删除：OCCT 预编译资产 `actions/cache` + 回退下载、
`CADRUM_PREBUILT_URL` 覆盖、`timeout-minutes: 90`、cadrum pin 校验、新增 `occt-check` job。
**Linux 资产已实测可下载并核对**（21,748,928 B、sha256 与 GitHub Releases API 一致、tar 布局 OK、20 个静态库齐全）。
**但 CI 从未实跑**（本机无 ubuntu runner）。

---

## 3. 三个致命缺陷的闭合情况

| 缺陷 | 状态 | 证据 |
|---|---|---|
| 圆角是折面近似（`arc_steps=2`，R6 偏差 0.457 mm） | ✅ **OCCT 路径已修** | 切除量 `618.053289415349` 与解析闭式 `80(36−9π)` 一致（1e-6）；审查者破坏性验证：改回解析优先后体积少 225.479 mm³ |
| 抽壳导出写原体（内存 49,792 → STEP 400,000，8 倍） | ✅ **已修并被门禁钉死** | 抽壳件往返相对差 `0.000e0`，体积 49792；负向对照（换父体）相对差 7.03 被抓 |
| 完全没有惯量（`grep -r inertia` = 0） | ✅ **已修** | 盒 `Ixx=1.1866666667e9`、平移 +1000 后 `Iyy=4.4166666667e11`（世界原点、单位密度）；解析后端仍诚实返回 `None` |

---

## 4. 执行期发现的 6 条**契约/文档错误**（已按"契约意图"实现并登记）

见 `docs/PHASE15_HANDOVER.md` §12b，摘要：

1. 契约 **D9.1** 要求 `edge_polylines` "保留 NaN 分隔"，但解析后端、契约**自己的 mock**、GUI 三方都是 **stride-7** → 按 stride-7 实现。
2. 交接 §7.3 要求用 `longest_top_edge_id` 临时取边，但该函数取全局最长边（100 mm，切除 772.5666），与验收值 618.0533（L=80）数学不相容。
3. 交接 §7.3 的 selector 示例（`WithinSphere{[50,40,50], r=60}`）实际会选中 **2 条**边，不是 1 条。
4. survey §3.3 的 `EdgeConvexity` 探针配方（`n=n1+n2`）**数学上无效**（凸凹同结果）→ 改用 `d=normalize(n1−n2)` 双探针。
5. 计划 T2m brief 说盒棱 `dihedral = 90°`，但解析后端用**外二面角**（凸 90° 棱 = **270°**）。
6. 契约 **D15.5**（shell 空选择器必须 `Err`）与 **D4.4**（封闭盒 `-2` 是 `Ok` 64384）冲突 → 公开 API 严格按 D15.5，封闭抽壳事实用内部 `shell_core` 单测固定。

---

## 5. 诚实清单：**没做到的 / 已知限制**

| # | 限制 | 后果 | 状态 |
|---|---|---|---|
| ~~**C**~~ | ~~STEP 桥引入**缝边**（1 邻面边）；契约 D7.5 要求"非恰好两面相邻 → `Err`"，导致 `EdgeConvexity` 让**整条选择器**失败~~ | ~~带孔/带圆柱面的桥接体上，DSL 默认圆角选择器回退解析 → 折面圆角~~ | ✅ **已修**（勘误 #7）：1 邻面边分类为 `SmoothTangent`，与解析后端 `brep.rs:829` 及本 crate `edge_metadata` 的既有语义一致。修后 `capability_boundary_eval` 的 live 管线（`extrude→drill→fillet→chamfer`）在 `--features occt` 下通过，该文件的 `cfg` 门停已撤销 |
| ~~**A**~~ | ~~`"changed nothing"` 不变量在桥接体上不触发~~ | ~~开顶盒 `t=-40` 在桥接产品路径返回 `Ok` 349629.63~~ | ✅ **已修**：`apply_shell` 增加**分轴**几何前条件（**开放轴**需 `|t| <` 该轴尺寸、**闭合轴**需 `2|t| <`，且比较前扣掉松 bbox 的公差），在 no-op 守卫**之后**判定（不改变直建盒的既有诊断），违反即 `Err("apply_shell: impossible thickness: …")`；`AutoKernel` 对该前缀不回退解析（避免用解析后端更误导的文案掩盖真因）。回归护栏 `open_top_shell_feasibility_is_per_axis` 钉住 `t=2/30/35/39` 合法、`t=40` 拒绝 |
| **P1** | `AutoKernel` 不暴露解析句柄只读访问器（D10 要求句柄表私有） | OCCT 模式下 5 项解析专属能力（精确剖面/G0–G2/曲率/SDF/IGES+HLR）显式 `tool_unsupported`；3 条 mcp 测试按 `cfg` 门停 | 登记；修法要加 `AutoKernel` 只读诊断接口（属 T5 写域 + 契约变更），留待后续 |
| **D** | OCCT 倒角对桥接阀体 4 条底边 `d=1/0.5` 拒绝 | `Err`（D15.4 禁止静默夹紧，行为正确） | OCCT 几何限制 |
| **CI** | 未实跑 | ubuntu 上 cadrum 预编译能否编译/链接/测试未知 | 如实声明；Linux 资产本身已实测可下载且 sha256 与 release 一致 |
| 内存 | 桥接中间 OCCT 句柄不回收 | 每次解析 base 上的 OCCT-first 特征泄漏 1 个不可达 `cadrum::Solid` | 需 kernel-occt 的 delete/GC API |
| 测试 | `apply_shell` 的 OCCT→解析回退分支无测试 | 无稳定公开夹具 | 如实声明 |

**另外两条本次执行中发现的真实缺陷已修复**（T3b）：
- `edge_metadata` 遇一条 0 长度采样边就毒死整通道 → 已改为 per-edge 容错（长度 0/切线 0/SmoothTangent）。
- `apply_fillet`/`apply_chamfer` 无结果不变量，OCCT 对 `100×80×6` 盒 `r=3.5/4/5` **返回 `Ok` 但体积 62k/78k/76.5k > 输入 48k、bbox 伸出 17–24 mm、非水密** → 已加"体积不得增大 + bbox 不得超出"不变量，违反即 `Err`。

**还有一条 T3b 的修复引发了"能力静默退化"，已由 T3b 独立审查抓出并由 Lead 修复**：
- 「体积不得增大」是**凸边**的事实；凹边圆角合法地**增加**材料。不变量初版无条件套用，
  把 L 形体的合法凹圆角从 `Ok gain=42.9203673`（解析闭式 `50*(4−π)`，相对差 8e-13）误杀成 `Err`。
  而 DSL 确实支持 `target = edges(concave)`（`parser.rs:688`、`evaluator.rs:768/775`），
  `dfm.rs` 的自动修复片段推荐的正是它。
- 修复：新增 `selection_is_all_convex()`，用 `probe_edge_convexity` 逐条探凸凹，
  **只有所选边全为凸边时才启用体积不变量**（bbox 与水密两条保持无条件）。
  修复后：凹圆角恢复 `gain=42.920367320534`；P3 仍被拒（`r=3.5/4/5` → `Err`，`r=2` → `Ok 47372.06`）。
  回归护栏：`fatal_defects.rs::concave_fillet_adds_material_and_is_not_rejected`。
- 这条是"门禁全绿但能力退化"的典型案例：当时 `occt_capability_eval` 的 row 3 允许 `Err`，
  所以**测试全绿并不能证明能力还在**——只有独立审查的 A/B 受控实验才抓得住。

---

## 6. 证据索引

| 内容 | 路径 |
|---|---|
| 最终门禁 | `docs/evidence/T11.log`、`T11_final_gates.log`、`T11_82parts_raw.log` |
| 逐任务证据 | `docs/evidence/T{1,2,3,4,2m,4.5,5,5.5,6,6.5,10a,10b1,10b2,3b}.log` |
| 独立审查 | `docs/evidence/plan_review/T*_REVIEW.md`（每任务一个全新审查者） |
| 断言归属表 | `docs/evidence/T6.5_assertion_ownership.md` |
| 契约勘误 + 深层缺陷登记 | `docs/PHASE15_HANDOVER.md` §12b / §12c |
| 执行协议与提示词 | `docs/PHASE15_HANDOVER.md`（全文） |

---

## 7. 下一步（不在本阶段范围）

| 阶段 | 内容 |
|---|---|
| Phase 15A **已完成**的收尾 | ① 缝边语义（契约 D7.5 / 勘误 #7）已改并撤销对应 `cfg` 门停 ② 桥接体抽壳漏检（A）已修 ③ 凹圆角误杀已修 ④ mcp 门停已收窄 ⑤ CI 补 tarball sha256 校验。证据 `docs/evidence/T11.log` §9 + `plan_review/FOLLOWUP_REVIEW.md` |
| Phase 15A **仍建议**做 | ① 给 `AutoKernel` 加只读诊断接口，解开 P1（5 项解析专属能力在 OCCT 模式下不可用）② OCCT 的 HLR/IGES 通道（属 15B TB2）③ **在 ubuntu 上把 CI 真跑一次**（目前只做了本机等价验证） |
| **Phase 15B / TB1** | 干涉窄相：任意三角网格-网格求交（BVH + 三角对 + 深度） |
| **Phase 15B / TB2** | 图纸最小闭环：HLR 视图 + 尺寸 + 标题栏 + DXF |
| **Phase 15C** | 82 件装配迁移（世界 2）：9 个自由函数构造入口 + 48 处 `BRepSolid`（14–22 天） |
| 需 fork cadrum | 真水密（`BRepCheck`）、壳数、面-边邻接、变半径圆角、拔模（要动 C++ 工具链） |
