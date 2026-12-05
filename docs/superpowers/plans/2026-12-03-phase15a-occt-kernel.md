# Phase 15A：OCCT 内核接入（世界 1：DSL/MCP 路径）—— Subagent-Driven 执行计划（v2）

> **For agentic workers:** 本计划由 Lead 按"任务 → 子代理 → fresh 审查者 → 合并"循环执行。每个任务的 brief 可直接复制给子代理。步骤用 `- [ ]` 勾选跟踪。
> **前置契约**：`docs/evidence/T15.0b_contract.md`（**v2，D1–D16**，已定，执行者不得改）
> **评审依据**：`docs/evidence/plan_review/PLAN_REVIEW.md`（B1–B12 + §9/§10 收口）、`PLAN_REVIEW_2.md`（S1–S11）、`CADRUM_API_SURVEY.md`（API 手册）、`LEAD_STRUCTURAL_FINDINGS.md`（F1–F7）
> **v1 → v2 的实质变化**：见 §0.2。**v1 的 T7/T8/T9（82 件迁移）整体移出本阶段**（理由见 §7）。

**Goal:** 让 OCCT 成为"解析后端做不好或做不了"的六件事的权威后端——**真圆角、真倒角、真抽壳、真惯量、诚实的水密判定、导出权威**——并建立"导出往返一致性"门禁。**产品默认行为不变**（feature `occt` 默认关闭，见契约 D14）。

**Architecture:** 新增 `aether-kernel-occt` crate，把所有 OCCT 调用关在这一个 crate 内。`OcctKernel` 用 `Mutex<HashMap<u64, Solid>>` 句柄表（`Solid` 是 `Send + !Sync`，契约 D1）。`AutoKernel` 按**能力路由**（契约 D16）：图元/布尔/扫掠走解析 fast path，圆角/倒角/抽壳/惯量/水密/导出走 OCCT；跨后端时几何过 STEP 单向桥（契约 D9）。`AutoKernel` 是唯一句柄分配者（契约 D10）。

**Tech Stack:** Rust 1.99.0、`cadrum = "=0.9.2"`（MIT 绑定 + 预编译静态 OCCT **8.0.1**）、既有 `GeometryKernelTrait`、`cargo test -j 1`。

**Spec:** `docs/superpowers/specs/2026-12-03-phase15-industrial-kernel-design.md`（M15.1–M15.4 属本阶段；M15.5/M15.6 属 15B；M15.7 属 15C）

---

## 0. 先把三件事说清（否则会写错代码）

### 0.1 两个"世界"

| | 世界 1（本阶段） | 世界 2（15C，本阶段不做） |
|---|---|---|
| 入口 | `GeometryKernelTrait` → `HybridGeometryKernel` / `AutoKernel` | `chassis.rs` / `porsche911.rs` / `turbofan_engine.rs` 直接调 kernel 自由函数 |
| 谁在用 | DSL 求值器、MCP 工具、HTTP `/api/evaluate`、UI 时间线 | 82 件装配构建器、CATIA 基线 |
| 是否经过 trait | 是 | **否**（`grep HybridGeometryKernel crates/aether-app/src/` = 0） |
| 三个致命缺陷 | **全部在这里**（`capability_boundary_eval.rs` 就是复现脚本） | 基本无关：chassis 0 次 fillet/shell、turbofan 0 次、porsche 各 1 次 |

**所以本阶段只做世界 1。** 世界 2 的迁移不是"把 chassis 接到 `AutoKernel`"（它不经过 trait），而是替换 9 个自由函数构造入口 + 48 处 `BRepSolid` 引用，并处理 `NotOne(n)`、`union(a,a)`、`exact_brep_parts` 语义、6 个测试文件与 2 个 fixture——见 §7。

### 0.2 v1 计划里被实测推翻的六件事（这是重写的原因）

| # | v1 的写法 | 实测 | 本计划怎么改 |
|---|---|---|---|
| 1 | "`AutoKernel` 先试解析 fast path，失败再 fallback OCCT" | 解析 `apply_fillet` **会成功**（2 段折面近似），永远不触发 fallback → 交付后用户仍拿折面圆角 | **契约 D16 按能力路由**：圆角/倒角/抽壳/惯量/水密 OCCT-first |
| 2 | "T7/T8 迁移 chassis 到 `AutoKernel`" | 装配构建器不经过 trait | **移出本阶段**（§7） |
| 3 | "OCCT 体可通过 STEP 回填 `BRepSolid`" | OCCT→解析 **静默返回空实体**（volume=0/faces=0） | **契约 D9**：桥单向；OCCT 体用 `Solid::mesh` |
| 4 | "布尔用 `.build()`" | 不相交并集 `Err NotOne(n)`；`union(a,a)` 直接报错 | **契约 D3**：默认 `build_vec()`，`len != 1` 结构化报错 |
| 5 | "`is_watertight` 可能有更好实现" | 无 `BRepCheck`/壳数，`sew` 多壳假阴性且**无法拆壳** | **契约 D6**：sew 代理 + 导出往返门 |
| 6 | "冷构建 18 分钟不可复现" | 预置 `OCCT_ROOT` → **1m54s**；不预置 → 下载压缩包 37 MiB（解压 473 MB）≈24 min（慢，不是挂） | **契约 D13**：预置 `OCCT_ROOT` |

### 0.3 全局约束（每个子代理必须遵守）

- **工具链**：`export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"`，Rust 1.99.0。
- **`OCCT_ROOT` 必须预置**（否则首次要下载 37 MiB 压缩包 + 解压 473 MB，本机约 24 min）：
  `export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'`
  （若该目录不存在，先 `cp -r 'G:\newcad\target\spike-occt\target\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD' 'G:\newcad\target\occt-prebuilt\'`）
- **所有 `cargo build/test` 用 `-j 1`**；clippy 用 `-j 2`（这是唯一例外，理由：clippy 峰值低于 rustc+link）。本机 free commit 约 9 GB，**同一时刻最多 3 个 cargo 进程**。
- **`TMP`/`TEMP` 必须是 Windows 路径**：`export TMP='G:\newcad\target\tmp' TEMP='G:\newcad\target\tmp'`。POSIX 路径会让 MSVC 链接器报 `LNK1104`。
- **所有任务共享 target 目录**：`export CARGO_TARGET_DIR=G:/newcad/target`（worktree 之间共享编译产物，cargo 自己加锁；不要每个 worktree 冷编译一遍 OCCT）。
- **`cadrum = "=0.9.2"`**（精确 pin），**不得启用 `source` feature**（本机无 cmake/cl，契约 D13.4）。
- **不得放宽任何既有断言或容差**。新增能力必须配负向对照测试。
- **OCCT 在 `Ok` 时也可能是错的**：凡 OCCT 操作成功，必须用**独立的量值不变量**（体积/bbox/往返一致）再验一次（契约 D4 的 no-op、D3 的 no-solid）。
- **断言纪律**（契约 D12）：`cadrum::Error` 无 `PartialEq`/`Clone`，只能 `matches!` + `to_string().contains(..)`；变体名是 `Tesselation`（单 s）；bbox 断言用容差 `≤1e-5`。
- **默认构建必须与今天完全一致**：`cargo test -j 1 --workspace`（无 feature）必须 **178 passed**（实测 102 s，`R6_workspace_test.log`）。

## Review Focus（五类最容易漏、且最可能咬真实用户的输入）

1. **圆角半径超限**：真上限是相邻面尺寸。100×100×50 板顶面边：r=49 `Ok`、r=60 `Err(Fillet)`。**两个后端各自断言**（契约 D15）：OCCT r=60 `Err`；解析 r=60 `Ok` + `Some(warning)` 且 `fallback_value_mm ≈ 48`（相邻面最大安全值 ≈49，圆角自愈系数 **×0.98** → 48.02；倒角才是 ×0.95）。**不要写 `< 6`**——`<6` 只对 100×80×6 薄板成立（那是 `capability_boundary_eval.rs` T2.2 的几何）。
2. **抽壳静默 no-op**：封闭盒 `-30` 报 `Err`，但**封闭盒 `-2` 是 `Ok`**（体积 64384）——失败条件是"几何塌陷"，不是"有没有 open face"（契约 D4.4）。开顶盒 `-40` 返回 `Ok` 且体积不变 → 实现必须把它变成 `Err`。
3. **相切布尔**：圆柱 r=10、轴心 x=110 才是对 100 宽基体的真外切（x=100 时嵌入 10 mm）。断言体积**精确等于** 400000（`1e-9` 相对）且 `is_watertight`。
4. **不相交布尔**：两个不相交立方体 union → OCCT `build()` 是 `Err NotOne(2)`，`build_vec()` 是 `Ok len=2`。实现必须走 `build_vec()` 并对 `len != 1` 给出结构化 `Err`（契约 D3）。
5. **跨后端桥丢几何**：解析建的体交给 OCCT 继续加工，体积必须保持（`1e-9` 相对）。实测 STEP 桥 `2.91e-16`（盒）/`6.04e-12`（带孔盒）（`R4_bridge.log`）。

---

## 执行协议（Lead 与所有子代理共同遵守）

### 每个子代理的工作方式
1. **独立 worktree**：Lead 建 `git worktree add .worktrees/<task-id> -b task/<task-id>`。子代理只在该目录工作，**绝不写 `G:/newcad` 主树**。
2. **开工第一件事**：读 `docs/evidence/T15.0b_contract.md`（v2）与本任务 brief；再读 `docs/evidence/plan_review/CADRUM_API_SURVEY.md` 里与本任务相关的节。
3. **TDD**：先写失败测试 → 跑它确认失败（贴真实输出）→ 实现 → 跑通 → 提交。
4. **一个任务一个 commit**，conventional message（`feat(kernel-occt): …`）。
5. **只 stage 自己改的文件**（`git add <path>`），绝不 `git add -A`。
6. **证据落盘**：`docs/evidence/<task-id>.log`，含失败测试原始输出、通过后计数、实测数字。
7. **不得触碰其他任务的写域**；必须改别人的文件时停下来报告。
8. **发现契约 D1–D16 任一条不成立**：停下，写进 `T<NN>.log`，报 Lead 改契约，**不得在代码里偷偷绕过**。

### 每个任务后的审查（fresh reviewer）
Lead 派一个**没有参与实现**的子代理审查 diff。审查者必须：独立复现声明的门禁命令；检查是否有断言被放宽/`#[ignore]`/硬编码通过值；检查是否有"OCCT 返回 Ok 就认为对"的盲区；输出 `PASS` / `CHANGES_REQUIRED` + 具体问题。**不通过不进下一波次。**

### 停损规则

| 情形 | 处理 |
|---|---|
| `cargo build` 因 `OCCT_ROOT` 未设而开始下载 | 立即停，设 `OCCT_ROOT` 重来（契约 D13） |
| 某任务超过预估 2 倍仍未收敛 | 提交已完成部分，标 `PARTIAL`，Lead 评估拆分 |
| 发现契约 D1–D16 任一条不成立 | 停止该任务，报告 Lead，改契约后再继续 |
| 任务导致全量测试变红且 30 分钟内修不好 | `git revert` 该提交，标 `blocked`，继续其他任务 |
| OCCT 某 API 行为与 `CADRUM_API_SURVEY.md` 不符 | 记录实测，更新 survey，**不得在代码里绕过** |

---

## 任务总表

写域互斥；同一写域同一时刻只能有一个 owner。

| ID | 交付物 | 依赖 | 写域 | 预估 | 波次 |
|---|---|---|---|---|---|
| **T1** | `aether-kernel-occt` crate 骨架（句柄表 + 图元 + `topology` id 映射 + `longest_top_edge_id` + **8 个模块 stub**）；`GeometryKernelTrait` 扩展（6 个新方法，全带默认 `Err`）+ `SolidMetricsContract`；**OCCT 的 `solid_metrics` 全量实现**；解析内核实现 6 个新方法（含空实体防线）；冷构建配方落盘 | T0 | `crates/aether-kernel-occt/`、`crates/aether-contracts/src/lib.rs`、`crates/aether-kernel/src/{tessellator,lib}.rs`、根 `Cargo.toml`、`docs/evidence/T1.log` | 2–3 天 | 1 |
| **T2** | 布尔（`build_vec` + `NotOne` 结构化错误）+ STEP 读写 + `is_watertight` 边界测试 | T1 | `crates/aether-kernel-occt/src/{boolean,io}.rs`、`tests/{boolean_step,watertight}.rs`、`docs/evidence/T2.log` | 2 天 | 2 |
| **T3** | fillet / chamfer / shell（向内 + 塌陷判据 + no-op 不变量 + 空选择器拒绝）；惯量的**平移盒对照测试**（实现归 T1） | T1 | `crates/aether-kernel-occt/src/features.rs`、`tests/fatal_defects.rs`、`docs/evidence/T3.log` | 2–3 天 | 2 |
| **T4** | OCCT 语义选择器（11 谓词；`FromFeature`/`Vertices` 显式 Err；u64→u32 映射） | T1 | `crates/aether-kernel-occt/src/selector.rs`、`tests/selector.rs`、`docs/evidence/T4.log` | 2–3 天 | 2 |
| **T2m** | `Solid::mesh` → `TessellatedSolidContract`；面/边元数据；`export_snapshot` 的 OCCT 实现 | T1,T4 | `crates/aether-kernel-occt/src/{mesh,metrics}.rs`（`metrics.rs` 只放元数据辅助，`solid_metrics` 本体归 T1）、`tests/mesh_metadata.rs`、`docs/evidence/T2m.log` | 2 天 | 2 |
| **T10a** | crate 内 feature gate（`cadrum` optional + `default=["occt"]` + 双形态空壳） | T1 | `crates/aether-kernel-occt/Cargo.toml`、`crates/aether-kernel-occt/src/lib.rs`、`docs/evidence/T10a.log` | 0.5 天 | 2 |
| **T4.5** | **把 T3 的临时取边逻辑替换成 T4 的语义选择器**（S8 的闭合） | T3,T4 | `crates/aether-kernel-occt/src/{features,topology}.rs`、`tests/fatal_defects.rs`、`docs/evidence/T4.5.log` | 0.5–1 天 | 2c |
| **T5** | `AutoKernel`：句柄命名空间（D10）+ 20 方法路由矩阵（D16）+ 单向桥（D9）+ fallback 记录（D2） | T2,T3,T4,T2m,T4.5 | `crates/aether-kernel/src/{auto_kernel,lib}.rs`、`crates/aether-kernel/Cargo.toml`、`tests/auto_kernel.rs`、`docs/evidence/T5.log` | 3–4 天 | 3 |
| **T10b1** | feature 声明与传播 + 依赖 optional + `AutoKernel` 的 `#[cfg]` 门（让"默认不拉 OCCT"真的成立） | T5 | `crates/{aether-kernel,aether-app,aether-lang,aether-mcp}/Cargo.toml`、`crates/aether-kernel/src/{lib,auto_kernel}.rs`、`crates/aether-kernel/tests/auto_kernel.rs`、根 `Cargo.toml`、`docs/evidence/T10b1.log` | 1 天 | 3.5 |
| **T5.5** | 内核接管：`McpWorkspaceState.kernel` 换 `AutoKernel`；`active_solid()` 的 8 个消费点改走 trait 通道；导出改走 trait | T5,T10b1 | `crates/aether-mcp/src/tools.rs`、`crates/aether-mcp/Cargo.toml`、`crates/aether-app/src/{server,main,lib}.rs`、`crates/aether-app/tests/occt_mcp_smoke.rs`、`docs/evidence/T5.5.log` | 2–3 天 | 4 |
| **T6** | 导出往返门（6 特征组合 + 负向对照 + `BREP_WITH_VOIDS` 规则 + FACETED 白名单） | T5,T10b1 | `crates/aether-app/tests/export_roundtrip_gate.rs`、`crates/aether-app/tests/fixtures/faceted_whitelist.json`、`docs/evidence/T6.log` | 1–2 天 | 4 |
| **T6.5** | 断言归属表 + OCCT 能力评估（**显式 N 条复现步骤表**） | T5.5,T6 | `crates/aether-app/tests/`（新增/注释）、`docs/evidence/T6.5.log`、`docs/evidence/T6.5_assertion_ownership.md` | 1–2 天 | 5 |
| **T10b2** | `--no-default-features` 纯解析验证 + CI（`OCCT_ROOT` 缓存、`CADRUM_PREBUILT_URL`、timeout、`--features occt` job） | T10b1,T5.5 | `.github/workflows/ci.yml`、`docs/evidence/T10b2.log` | 0.5–1 天 | 5 |
| **T11** | 全量门禁 + 两套后端各跑一遍 + 报告更新（Lead 亲做） | 全部 | `docs/evidence/`、根报告、spec（若需） | 1–2 天 | 6 |

**串行总计 ≈ 20–29 天；关键路径（含波次并行）≈ 15–20 天。** 依据：T1 要建 crate 与 **20 个** trait 方法的骨架（14 既有 + 6 新增）；T5 是本次最难（20 行路由矩阵 + 桥 + 命名空间 + fallback 语义）；T5.5 要改 8 个 `active_solid` 消费点并逐点判定"OCCT 能不能做"。**估时未经验证，T1 跑完后 Lead 重估一次。**

### 依赖图与波次

```
T0 ─► T1 ─┬─► T2 ─────────────────────────┐
           ├─► T3 ─┐                        │
           ├─► T4 ─┴─► T4.5 ────────────────┼─► T5 ─► T10b1 ─┬─► T5.5 ─┬─► T6.5 ─┐
           ├─► T2m ─────────────────────────┘                 │         │         ├─► T11
           └─► T10a ────────────────────────────────────────── └─► T6 ─┴─► T10b2 ─┘
```

> **读法**：T4.5 需要 T3 与 T4 都合并；T5 需要 T2/T3/T4/T2m/T4.5；T10b1 之后 T5.5 与 T6 可以并行；T6.5 需要 T5.5+T6；T10b2 需要 T10b1+T5.5；T11 需要全部。T10a 只依赖 T1、不被任何任务依赖（它保证 crate 自身可关 feature），可与批 2 同批。

| 波次 | 并行任务 | 说明 |
|---|---|---|
| 1 | **T1** | 地基，必须单独做：它定义所有模块签名、id 映射、6 个新方法、`solid_metrics` 全量实现 |
| 2 | **T2 ∥ T3 ∥ T4 ∥ T2m ∥ T10a**（并发上限 3，分两批） | 五者写域是不同文件（`lib.rs` 只在 T1/T10a 动）。**批 1：T2∥T3∥T4**；**批 2：T2m∥T10a**（T2m 需 T4 的 `query_selector` 做交叉断言） |
| 2c | **T4.5** | 依赖 T3 与 T4 都合并后才可能替换临时逻辑 |
| 3 | **T5** | 需要 T2+T3+T4+T2m+T4.5 全部合并 |
| 3.5 | **T10b1** | 必须在 T5.5/T6/T6.5 用 `--features` 之前完成，否则顺序死锁 |
| 4 | **T5.5 ∥ T6** | 写域不同（mcp/app src+tests vs app tests/fixtures） |
| 5 | **T6.5 ∥ T10b2** | 写域不同（app tests+docs vs ci.yml） |
| 6 | **T11** | Lead 亲做 |

> **为什么 T2m 排在批 2**：`lib.rs` 的 `mod` 行由 T1 一次挂全（8 个 `mod`），T2m 因此不需要动 `lib.rs`；但 `metrics.rs` 与 T1 的 `solid_metrics` 有交集，所以批 2 让 T2m 在 T1 的 `solid_metrics` 落地之后再动 `metrics.rs`，避免两人抢同一文件。
> **为什么 T10b1 必须早**：T5 会无条件加 `aether-kernel → aether-kernel-occt` 依赖；若不立刻改成 optional + feature，波次 3 之后默认构建就会拉 OCCT，违反 D14。

---

## T1 brief（可直接复制给子代理）

**Files:**
- Create: `crates/aether-kernel-occt/{Cargo.toml,src/lib.rs,src/primitives.rs,src/topology.rs,src/boolean.rs,src/io.rs,src/features.rs,src/selector.rs,src/mesh.rs,src/metrics.rs}`
- Create: `crates/aether-kernel-occt/tests/{primitives.rs,send_sync.rs}`
- Modify: 根 `Cargo.toml`（members）、`crates/aether-contracts/src/lib.rs`、`crates/aether-kernel/src/tessellator.rs`、`crates/aether-kernel/src/lib.rs`

**Step 1：先把冷构建配方固化（契约 D13）**

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp' TEMP='G:\newcad\target\tmp'
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
test -d "$OCCT_ROOT" || { mkdir -p 'G:\newcad\target\occt-prebuilt'; cp -r 'G:\newcad\target\spike-occt\target\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD' 'G:\newcad\target\occt-prebuilt\'; }
export CARGO_TARGET_DIR=G:/newcad/target
time cargo build -j 1 -p aether-kernel-occt
```
Expected: 成功；**记录耗时**（预置 `OCCT_ROOT` 时应为分钟级；若开始下载并解压 473 MB 说明 `OCCT_ROOT` 没生效，停下）。把配方与耗时写进 `docs/evidence/T1.log`。

**Step 2：trait 扩展（`crates/aether-contracts/src/lib.rs`）**

新增一个契约结构：
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolidMetricsContract {
    pub volume_mm3: f64,
    pub surface_area_mm2: f64,
    pub centroid_mm: [f64; 3],
    pub bbox_min_mm: [f64; 3],
    pub bbox_max_mm: [f64; 3],
    /// `None` = 该后端不提供惯量（解析后端恒 `None`）；**不许返回全零矩阵冒充**（契约 D5）。
    pub inertia_world_origin_unit_density: Option<[[f64; 3]; 3]>,
    pub is_watertight: bool,
}
```

给 `GeometryKernelTrait` 追加 **6 个方法，全部带默认 `Err` 实现**（不破坏 `DeterministicMockKernel`）：
```rust
fn solid_metrics(&self, _h: u64) -> Result<SolidMetricsContract, String> { Err("solid_metrics not implemented".into()) }
fn solid_mesh(&self, _h: u64) -> Result<TessellatedSolidContract, String> { Err("solid_mesh not implemented".into()) }
fn face_metadata(&self, _h: u64) -> Result<Vec<FaceMetadataContract>, String> { Err("face_metadata not implemented".into()) }
fn edge_metadata(&self, _h: u64) -> Result<Vec<EdgeMetadataContract>, String> { Err("edge_metadata not implemented".into()) }
fn write_step(&self, _h: u64) -> Result<Vec<u8>, String> { Err("write_step not implemented".into()) }
fn read_step(&self, _bytes: &[u8]) -> Result<u64, String> { Err("read_step not implemented".into()) }
```
文档注释必须写死：`inertia` 是 **world origin, unit density (mass = volume)**（契约 D5）；`is_watertight` 是**单壳闭合代理**，多壳假阴性（契约 D6）；`face_metadata`/`edge_metadata` 的 id 是**该 handle 当前版本内有效的 u32 重映射**（契约 D7.3）。

**Step 3：解析内核实现这 6 个方法（`crates/aether-kernel/src/tessellator.rs`）**
- `solid_metrics`：从 `StoredSolidState` 取 volume/area/centroid/bbox/is_watertight；`inertia_world_origin_unit_density` 一律 `None`（解析后端不提供惯量，契约 D5），文档注明"要惯量请用 OCCT 后端"。
- `solid_mesh`：`tessellate_brep_solid(&st.solid)`。
- `face_metadata` / `edge_metadata`：复用 `to_face_metadata` / `to_edge_metadata`。
- `write_step`：`StepPart21Writer` → `Vec<u8>`；`read_step`：`StepPart21Parser::parse_stp_to_solid` → `BRepSolid` → `StoredSolidState` → handle。**并加一道防线**：解析结果 `volume <= 0 || faces.is_empty()` → `Err`（避免把空实体当成功，契约 D9 决策 3）。

**Step 4：`OcctKernel` 骨架**

```rust
pub struct OcctKernel {
    solids: std::sync::Mutex<std::collections::HashMap<u64, cadrum::Solid>>,
    next_id: std::sync::atomic::AtomicU64,
}
impl OcctKernel { pub fn new() -> Self; }
impl GeometryKernelTrait for OcctKernel {
    // 本任务实现：create_box / create_cylinder / solid_metrics /
    //             mirror_solid / translate_solid        （后两个是 D16 #9/#10 的回退目标，必须真的能用）
    // 其余方法先 Err("T<NN>: not implemented yet")，由 T2/T3/T4/T2m 各自补齐
}
```
- `create_box` = `Solid::cube(DVec3::ZERO, DVec3::new(dx,dy,dz))`
- `create_cylinder` = `Solid::cylinder(r, DVec3::new(0,0,height))` 再 `rotate` 到给定轴、`translate` 到 `center`
- **`solid_metrics` 由 T1 一次实现完**（不是 stub）：`volume()`/`area()`/`center()`/`bounding_box()`/`inertia()`/`sew(iter_face(),1e-6).is_ok()`。这样 T2/T3/T4/T2m 在自己的门禁里能直接调它（`PLAN_REVIEW_3` 的 1.3）。
- `topology.rs` 必须提供：
  - **D7.3 的 id 映射**：`FaceIndex`/`EdgeIndex`（1 基、按 `iter_face()`/`iter_edge()` 遍历序、`u64 → u32`），供 T4/T2m/T2 共用；
  - **`longest_top_edge_id(&Solid) -> Option<u64>`**：给 T3 在 T4 合并前做临时取边用（T4.5 会把它删掉）。
- **8 个模块**全部在 `lib.rs` 里 `mod` 挂上（`primitives/topology/boolean/io/features/selector/mesh/metrics`），stub 方法委派过去——这样 T2/T3/T4/T2m 只改自己的文件，不动 `lib.rs`。

**Step 5：写失败测试 `tests/send_sync.rs`（先失败）**
```rust
fn assert_send_sync<T: Send + Sync>() {}
#[test] fn occt_kernel_is_send_and_sync() { assert_send_sync::<aether_kernel_occt::OcctKernel>(); }
#[test]
fn handle_table_survives_a_thread_boundary() {
    use aether_contracts::GeometryKernelTrait;
    let k = std::sync::Arc::new(aether_kernel_occt::OcctKernel::new());
    let k2 = std::sync::Arc::clone(&k);
    let h = std::thread::spawn(move || k2.create_box(10.0, 10.0, 10.0, "t").unwrap()).join().unwrap();
    let v = k.solid_metrics(h).unwrap().volume_mm3;
    assert!((v - 1000.0).abs() < 1e-9, "volume across threads: {v}");
}
```

**Step 6：`tests/primitives.rs`（精确体积，3 个 `#[test]`）**
- `box_volume_is_exact`：`100×80×50` → `400000.0`（`1e-12` 相对）；`surface_area_mm2 == 34000.0`；bbox 三对值（容差 `1e-5`）；`centroid == [50,40,25]`；`inertia_world_origin_unit_density == Some([1.1866666667e9, …, 2.1866666667e9])`。
- `cylinder_volume_is_exact`：`r=12, h=50` → `π*144*50 = 22619.4671058465`（`1e-12` 相对）；bbox `[-12,-12,0]-[12,12,50]`（容差 `1e-5`）。
- `rotated_cylinder_is_placed_correctly`：轴 `+X`、`center=[100,0,0]`、`r=5,h=40` → bbox `[100,-5,-5]-[140,5,5]`（容差 `1e-5`），体积 `π*25*40`。

**Step 7：跑通 + 门禁 + 提交**
```bash
cargo fmt --all -- --check
cargo clippy -j 2 -p aether-kernel-occt -p aether-contracts -p aether-kernel --all-targets -- -D warnings
cargo test -j 1 -p aether-kernel-occt          # 期望 5 passed（send_sync 2 + primitives 3）
cargo test -j 1 --workspace                    # 既有 178 必须仍全绿
git add crates/aether-kernel-occt crates/aether-contracts/src/lib.rs crates/aether-kernel/src Cargo.toml docs/evidence/T1.log
git commit -m "feat(kernel-occt): Mutex handle table, primitives, trait extension, module skeleton"
```

**汇报格式**：冷构建耗时与配方 · 6 个新 trait 方法清单 · id 映射规则一句话 · 并发测试结果 · 既有 178 是否仍全绿 · 任何与契约不符的实测。

---

## T2 brief（布尔 + STEP IO + 水密代理）

**Files:** Modify `crates/aether-kernel-occt/src/{boolean,io}.rs`；Create `tests/{boolean_step,watertight}.rs`

**Step 1：失败测试（三种运算 + 不相交 + 重复实体）**
```rust
// 两个 10 mm 立方体，b 沿 +x 平移 7 mm：a=1000, b=1000, 重叠=300
#[test] fn subtract_gives_700()  { /* [1,-2,0]  → 700.0, 1e-9 相对 */ }
#[test] fn intersect_gives_300() { /* [1,2,0]   → 300.0 */ }
#[test] fn union_gives_1700()    { /* [1,0,2,0] → 1700.0 */ }

#[test]
fn disjoint_union_is_reported_not_silently_truncated() {
    // 契约 D3.2：两个不相交立方体 → 必须 Err，且错误文本含 "disjoint" 与实体个数 "2"
    // 绝不能返回第一个实体、也绝不能返回体积 1000 的"成功"
}
#[test]
fn duplicate_solid_union_is_an_error_not_a_panic() {
    // union(a,a) 在 cadrum 是 Err Boolean("BOPAlgo_CellsBuilder reported errors")
    // 实现必须转成自己的结构化 Err（含 "duplicate"），且不得 panic
}
#[test]
fn subtract_that_consumes_everything_is_an_error() {
    // 用完全覆盖 a 的大盒子 subtract → Err（含 "no solid"），不是体积 0 的成功
}
```

**Step 2：跑确认失败。**

**Step 3：实现**（契约 D3）
- 一律 `Solid::boolean(...).build_vec()`；`len == 1` 正常；`len == 0` → `Err("boolean produced no solid …")`；`len > 1` → `Err("boolean produced {n} disjoint solids …")`。
- **重复实体**：`OcctKernel` 只做**兜底** `Err("duplicate solids …")`（含 cadrum 的 `Boolean("BOPAlgo_CellsBuilder reported errors")` 原文）；**真正的去重（返回 base）在 `AutoKernel` 里做**（契约 D3.3 的两层分工）。
- `write_step(h)`：`Solid::write_step(&[&solid], &mut Vec<u8>)`；`read_step(bytes)`：`Solid::read_step` → **拒绝空 `Vec`**（cadrum 读不到实体返回 `Ok(vec![])`）与 `len > 1`。
- `is_watertight` 本体已在 T1 的 `solid_metrics` 里实现；**本任务只写边界测试**：闭合盒 → `true`；开顶抽壳件 → `true`（单壳）；封闭双壳抽壳件（内腔）→ **`false`（假阴性，文档已声明）**；并断言文档注释里有"多壳假阴性"这句话。

**Step 4：STEP 往返 + 相切**
```rust
#[test] fn step_roundtrip_preserves_volume() { /* 误差 < 1e-12；STEP 文本含 MANIFOLD_SOLID_BREP，不含 FACETED_BREP */ }
#[test]
fn externally_tangent_tool_leaves_volume_exactly() {
    let base = k.create_box(100.0, 80.0, 50.0, "base").unwrap();
    let cyl  = /* r=10, h=60, center=[110,40,-5], axis=+Z */;
    let out = k.boolean_op(base, cyl, BooleanSubtract, "tangent").unwrap();
    let m = k.solid_metrics(out).unwrap();
    assert!((m.volume_mm3 - 400_000.0).abs() / 400_000.0 < 1e-9, "external tangency changed volume: {}", m.volume_mm3);
    assert!(m.is_watertight);
}
```
（注意几何：**x=110 才是外切；x=100 会嵌入 10 mm**。）

**Step 5：门禁 + 提交**（同 T1 Step 7 的模式，scope 换 `-p aether-kernel-occt`，期望 `T2` 测试全绿）。

---

## T3 brief（圆角 / 倒角 / 抽壳 / 惯量）

**Files:** Modify `crates/aether-kernel-occt/src/features.rs`；Create `tests/fatal_defects.rs`

**Step 1：7 个测试（含 3 组正负对照）**
```rust
#[test] fn fillet_is_a_true_arc() {
    // 100x80x50 盒、选一条 80 mm 长边、r=6：切除 = L*(r^2 - pi*r^2/4) = 618.0532894154...
    // 用 400000 - 618.0533 断言，1e-6 相对。**selector 表达式必须写死**（例：
    // 选一条 80 mm 长边的可行写法（勘误 #3，WP-S13 已落正文）：
    //   And(EdgeParallel{axis:[0,1,0]}, WithinSphere{center:[0,40,50], radius:10.0})
    //   —— 100×80×50 盒的 80 mm 边平行于 Y，位于 z=50 的顶面；
    //      原示例 center:[50,40,50], radius:60.0 是错的：WithinSphere 对边用中点距离，
    //      两条顶面 Y 向边的中点 (0,40,50)/(100,40,50) 到 [50,40,50] 都是 50 ≤ 60 → 选中 2 条。
    //      radius 10 只罩住那一条，并用 `query_selector(...).len() == 1` 断言它真的只选中一条。
    //      不要用 axis=[0,0,1]（那选 50 mm 竖边）
    // 并在 T3.log 里记下它选中了几条边 == 1）
}
#[test] fn fillet_r49_succeeds_and_r60_errors() {
    // 100x100x50 板顶面边：r=49 Ok；r=60 必须 Err，且 e.to_string() 含 "Fillet"
}
#[test] fn shell_is_inward_and_matches_the_analytic_volume() {
    // 契约 D4.2：bbox 与输入一致（容差 1e-5）且体积 == 49792.0（1e-9 相对）
}
#[test] fn shell_collapse_is_an_error_not_a_success() {
    // 封闭盒（无 open face）t=-30（超半壁厚、几何自交）→ Err(Shell)
    // 注意：t=-2 在封闭盒上是 Ok（体积 64384），不要写成"封闭盒必 Err"（契约 D4.4）
}
#[test] fn shell_that_changes_nothing_is_rejected() {
    // 开顶盒 t=-40 → OCCT 返回 Ok 且体积不变 → 实现必须转成 Err（含 "changed nothing"）
}
#[test] fn inertia_is_about_world_origin_at_unit_density() {
    // 实现归 T1（solid_metrics）；本任务只写对照测试：
    // 原点盒 100x80x50：Some([...]) Ixx=1.1866666667e9, Iyy=1.6666666667e9, Izz=2.1866666667e9（1e-9 相对）
    // 平移 +1000 x 后：Iyy=4.4166666667e11（平行轴）。只测原点盒子会误通过。
}
#[test] fn empty_selector_is_an_error_not_a_silent_success() {
    // 契约 D15.5：selector 求值为空集 → Err（含 "no edges"）；不得返回 Ok(base)
}
```

**Step 2：跑确认失败。**

**Step 3：实现**
- `apply_fillet(base, selector, r, tag)`：**在同一把锁、同一 `Solid` 实例内**由 selector 取 `Vec<Edge::id()>`（T4 未合并前取边逻辑按**勘误 #2（WP-S13 已落正文）**：**不许用** `longest_top_edge_id`——它取全局最长边（100 mm），与验收值 618.0532894154 对应的 80 mm 边数学不相容；改为确定性几何规则「顶面 `x=min_x` 的 80 mm 边」，并在 `T3.log` 用 `// TEMP-SELECTOR:` 注释标出位置与替换任务 **T4.5**）→ `fillet_edges(r, edges)` → 返回 `(handle, None)`；`Err(Fillet(_))` 原样透传。
  **注意（契约 D1）**：`Edge` 不能 `clone` 出借用作用域，必须把 `iter_edge()` 的引用直接喂给 `fillet_edges`。
- `apply_chamfer` 同理（`chamfer_edges`）。**必须真的实现**——trait 的默认实现是静默 `Ok(base_handle)`。
- `apply_shell`：传 `-thickness.abs()`；成功后做体积不变量（相对变化 `< 1e-6` → `Err("changed nothing")`）+ bbox 一致性（容差 `1e-5`）。
- 三个特征方法都必须**拒绝空选择**（契约 D15.5）。
- **不要实现 `solid_metrics`**：它归 T1。惯量只写测试。

**Step 4：门禁 + 提交**，并确认 `cargo test -j 1 --workspace` 仍 178 个既有测试全绿。

---

## T4 brief（OCCT 语义选择器）

**Files:** Modify `crates/aether-kernel-occt/src/selector.rs`；Create `tests/selector.rs`

**Step 1：表驱动测试** —— **12 个变体**逐个覆盖（契约 D7）：
- 可实现 11 个：每个至少一个正例 + 一个反例。
- `FromFeature`：断言 `Err` 且错误文本同时含 `FromFeature` 与 `not supported`。
- `TopologyDomain::Vertices`：断言 `Err`（cadrum 无顶点枚举）。
- `NormalParallel` 作用在曲面（圆柱面）上：断言 `Err`（不是 `false`）。
- **id 稳定性测试**：同一 handle 连续两次 `query_selector` 返回**完全相同**的 `Vec<u32>`。（与 `face_metadata` 的交叉一致性断言归 T2m，避免本任务依赖批 2 的交付物。）

**Step 2：实现**
- 用 `topology.rs` 的 `FaceIndex`/`EdgeIndex`（D7.3）。
- `EdgeConvexity`：**二选一并写进 `T4.log`**：(a) 显式 `Err`；(b) 反查邻面 + `contains` 探针（配方 `CADRUM_API_SURVEY.md` §3.3），非两面相邻的边返 `Err`。
- **不得返回空集合冒充"没选中"**；"不可判定"一律 `Err`。

**Step 3：门禁 + 提交**，并在 `docs/evidence/T4.log` 里列出"每个谓词映射到哪个 OCCT 属性 + 哪些返 Err + 理由"。

**Step 4：额外交付物（T4.5 依赖）**：`pub fn resolve_edges(solid: &Solid, sel: &SemanticSelectorContract) -> Result<Vec<u64>, String>`（把选择器求值成可直接喂给 `fillet_edges` 的 `Edge::id()` 列表；空集必须 `Err`）。这条写进 T4 的 Interfaces。

---

## T4.5 brief（闭合 S8：替换临时取边逻辑）

**Files:** Modify `crates/aether-kernel-occt/src/{features,topology}.rs`（删除 `longest_top_edge_id`）、`tests/fatal_defects.rs`

**为什么有这个任务**：T3 与 T4 并行，T3 只能先用 `topology::longest_top_edge_id` 让测试绿；T4 合并后**没有任何后续任务会再打开 `features.rs`**——临时逻辑会永久留在生产路径上，导致 `apply_fillet` 对任何 selector 都倒同一条边（比"折面圆角"更糟）。

**Step 1：先证明替换没做（失败测试）**
```rust
#[test]
fn the_same_base_with_two_selectors_picks_different_edges() {
    // 100x80x50 盒上，selector A 选中顶面 4 条边（r=2）→ 体积减少量 V_A
    //                selector B 只选中 1 条 80mm 边（r=2）→ 体积减少量 V_B
    // 断言 V_A > 2.0 * V_B（4 条 vs 1 条）。注意这里测的是 OcctKernel 的 apply_fillet，
    // 它没有 fallbacks()；fallback 记录属于 AutoKernel（T5）。
    // 现在的临时逻辑会让两者相等 → 测试必须失败
}
```

**Step 2：替换** —— 把 `features.rs` 里所有 `// TEMP-SELECTOR:` 段落改成调用 `selector::resolve_edges(&solid, selector)`（T4 交付）；删掉 `topology::longest_top_edge_id`。

**Step 3：出口判据（写进 `T4.5.log`）**
- `grep -n "TEMP-SELECTOR\|longest_top_edge_id\|FIXME" crates/aether-kernel-occt/src/` **无输出**；
- 上面那条测试通过；
- T3 的 7 个测试仍全绿；
- `cargo test -j 1 -p aether-kernel-occt` 全绿。

---

## T2m brief（网格 / 元数据 / export_snapshot）

**Files:** Modify `crates/aether-kernel-occt/src/{mesh,metrics.rs 的元数据辅助部分}`；Create `tests/mesh_metadata.rs`

> **注意**：`solid_metrics` 本体（volume/area/centroid/bbox/watertight/inertia）**归 T1**，本任务不要实现它；`metrics.rs` 里只放"面/边元数据 → 契约"的辅助转换。

**Step 1：失败测试**
```rust
#[test] fn mesh_maps_to_the_contract_with_default_tessellation() {
    // fillet r6 体、Tessellation::default()：Mesh 62 verts / 144 indices / 48 face_ids（R4_bridge.log）
    // 断言 positions.len() == normals.len()、indices.len() % 3 == 0、
    // triangle_face_ids.len() == indices.len()/3、edge_polylines 非空、
    // dist_to_intersection 全 0（占位，文档已声明）
}
#[test] fn tighter_angular_deflection_adds_vertices() {
    // deflection_angular = 0.2 rad 时：顶点数 > 62、无 NaN、triangle_face_ids.len() == indices/3
    // （不要断言具体顶点数——R4 的 62/144/48 是 default 0.5 rad 的结果）
}
#[test] fn mesh_is_deterministic_on_the_same_solid() {
    // 同一 handle 连续两次 solid_mesh()（同一 Tessellation）：顶点数与索引数组逐元素相同
}
#[test] fn face_and_edge_metadata_are_populated() {
    // 盒：6 faces / 12 edges；face.area 之和 ≈ 34000（1e-6 相对）
    // edge.length 之和 ≈ 12 条棱总长；dihedral_angle_deg 对盒是 270°
    //   （勘误 #5，WP-S13 已落正文：解析后端用**外二面角** `180±bend`，凸 90° 棱 = 270°；
    //    任务书原先写的 90° 是错的，照抄会让同一 DSL 在两后端得到相反的凸凹语义。见 brep.rs 的
    //    exterior-dihedral 注释与 T2m.log §9.1）
    // 交叉断言（从 T4 移来）：face_metadata 的 face_id 集合 == query_selector(全部面) 的集合（同一映射，D7.3）
}
#[test] fn export_snapshot_works_for_an_occt_solid() {
    // ConstructiveStepSnapshot.main_solid_mesh 非空、faces.len()==6、volume_after_mm3==400000
    // provenance_feature == ""、is_inner_cavity == false（契约 D9.2 的占位必须显式）
}
```
**Step 2：实现**（严格按契约 D9.1/D9.2 的映射表；`Tessellation` 默认 `deflection_angular=0.5 rad` 太粗，**产品路径**由调用方指定，本任务提供一个 `occt_default_tessellation()` = `deflection_angular 0.2`）。
**Step 3：门禁 + 提交**。

---

## T10a brief（crate 内 feature gate）

**Files:** Modify `crates/aether-kernel-occt/{Cargo.toml,src/lib.rs}`

- `cadrum` 设为 `optional = true`；`[features] default = ["occt"]`、`occt = ["dep:cadrum"]`。
- `lib.rs`：`#[cfg(feature = "occt")] mod …` 全部模块；`occt` 关闭时 `OcctKernel` 提供一个**空壳**（`new()` 返回 `Err` 的方法全部返回 `Err("built without occt feature")`），保证 crate 仍能编译。
- 验收：`cargo build -j 1 -p aether-kernel-occt --no-default-features` 成功；`cargo tree -p aether-kernel-occt --no-default-features | grep -c cadrum` 为 0 —— **注意 `grep -c` 计数为 0 时退出码是 1**，脚本要写 `test "$(… || true)" -eq 0`（`PLAN_REVIEW_2.md` S6.3）。

---

## T5 brief（AutoKernel：命名空间 + 能力路由 + 单向桥 + fallback 记录）

**Files:** Create `crates/aether-kernel/src/auto_kernel.rs`；Modify `crates/aether-kernel/src/lib.rs`、`crates/aether-kernel/Cargo.toml`；Create `crates/aether-kernel/tests/auto_kernel.rs`（首行 `#![cfg(feature = "occt")]`——`AutoKernel` 本体被 cfg 门住，测试文件必须同样门住，否则默认构建编译失败）

**Interfaces:**
```rust
pub struct AutoKernel {
    analytic: HybridGeometryKernel,
    occt: OcctKernel,
    handles: Mutex<HashMap<u64, BackendRef>>,
    next_id: AtomicU64,
    fallbacks: Mutex<Vec<FallbackRecord>>,
}
pub enum BackendRef { Analytic(u64), Occt(u64) }
pub enum BackendKind { Analytic, Occt }
pub enum FallbackReason { Unsupported, BackendError(String), DegradedResult(String) }
pub struct FallbackRecord { pub feature: String, pub from_backend: BackendKind, pub to_backend: BackendKind, pub reason: FallbackReason }
impl AutoKernel { pub fn new() -> Self; pub fn fallbacks(&self) -> Vec<FallbackRecord>; }
```
（`BackendKind` / `FallbackReason` / `FallbackRecord` 定义在 `aether-contracts` 或 `auto_kernel.rs`，只定义一次。）

**Step 1：测试（不得有占位符）**
```rust
#[test] fn clean_box_goes_through_the_analytic_path_without_fallback() {
    let k = AutoKernel::new();
    let h = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let v = k.solid_metrics(h).unwrap().volume_mm3;
    assert!((v - 400_000.0).abs() / 400_000.0 < 1e-12);
    assert!(k.fallbacks().is_empty(), "plain box must not fall back: {:?}", k.fallbacks());
}
#[test] fn fillet_goes_to_occt_first() {
    // 契约 D16 #11：apply_fillet 必须 OCCT-first。
    // 断言：结果是真圆弧（体积 == 400000 - 618.0532894154，1e-6 相对）；
    //       且 fallbacks() 为空（没有发生回退）。
    // 这条测试是 v1 计划里缺失的那条——没有它，"交付后仍是折面圆角"不会被发现。
}
#[test] fn fillet_falls_back_to_analytic_self_healing_when_occt_errors() {
    // 契约 D15.3 指定几何：100x100x50 板、顶面边、r=60
    //   OCCT 返 Err(Fillet) → 回退解析 → Ok + Some(warning)，
    //   fallback_value_mm ≈ 48（自愈系数 ×0.98，相邻面最大安全值 ≈49）；
    //   fallbacks() 恰好 1 条，reason 是 BackendError。
    // **这个 ≈48 是从代码推的、未实测**：T5.log 必须记录实测值；偏差 >5% 回来改 D15.3。
}
#[test] fn mixed_handles_route_by_ownership() {
    // 契约 D16 的 R1 + 推论 2：
    //   h1 = create_box(...)            → 解析句柄
    //   h2 = apply_fillet(h1, ...)      → OCCT 句柄（成功后 h1 作废）
    //   h3 = boolean_op(h2, cyl, Union) → 必须走 OCCT（不能回桥），体积正确
    // 断言：fallbacks() 里没有"OCCT→解析"的记录（R2 禁止）；体积与解析预算值一致（1e-6）
}
#[test] fn chamfer_does_not_fall_back_to_silent_clamping() {
    // 契约 D16 #12 + D15.4：100x100x50 板、倒角 60 mm（超相邻面尺寸）→
    // AutoKernel 必须 Err，**不得**回退解析（解析会静默夹紧到 ~47.5 且无 warning）
}
#[test] fn the_bridge_preserves_volume_within_1e_9() {
    // 解析建带孔盒（解析布尔）→ OCCT 做 fillet（触发桥）→ 体积与"解析体积 - 圆角切除"一致
}
#[test] fn handles_never_collide_across_backends() {
    // 契约 D10：先解析建体拿 h1，再 OCCT 建体拿 h2；h1 != h2；
    // solid_metrics(h1) 与 solid_metrics(h2) 各自正确（1000 与 2000 之类可区分的值）
}
#[test] fn duplicate_union_returns_the_base_and_records_nothing() {
    // 契约 D3.3 两层分工：AutoKernel 在调 OCCT 前做 bbox+volume 去重，
    // union(a, a) 必须**正常返回 base 的几何**（体积不变），不得把 cadrum 的
    // Err Boolean("BOPAlgo_CellsBuilder reported errors") 暴露给上层
}
#[test] fn draft_extrude_never_silently_loses_draft() {
    // 契约 D8 / D16 #4：extrude_polygon(draft=1.5) 必须落到解析后端（有拔模），
    // 且 fallbacks() 里没有"OCCT 忽略 draft"这种记录
}
#[test] fn read_step_returns_the_backend_that_actually_parsed_it() {
    // 契约 D16 #20：OCCT 写出的 STEP（含 PCURVE）用解析 parser 会得到空实体 →
    // AutoKernel 必须回落到 OCCT 实现并返回 OCCT 归属的 handle，volume 正确
}
```

**Step 2：实现**
- 句柄命名空间按契约 D10。
- **按契约 D16 的 20 行矩阵逐行实现**（含 R1/R2/R3 三条总则）；**不许写成"先试解析"**。
- 桥：解析体 → `write_step` → **`self.occt.read_step(bytes)`**（不要直接调 `cadrum::read_step`——`aether-kernel` 不准直接依赖 cadrum，OCCT 调用必须关在 `aether-kernel-occt` 里）→ OCCT handle（契约 D9.1）。每次跨后端切换记一条 `FallbackRecord`；**R2 禁止的方向（OCCT→解析）必须直接 `Err`**。
- `export_snapshot`：按 handle 归属取数据；`volume_before/after` 从 `AutoKernel` 自己的记录取，不混算（契约 D16 推论 3）。

**Step 3：门禁 + 提交**。`T5.log` 必须写：**20 行矩阵逐行的实现方式**（哪几行是直接委托、哪几行有回退、哪几行 `Err`）、桥实测误差、9 条测试的实测数字。

---

## T5.5 brief（内核接管）

**Files:** Modify `crates/aether-mcp/src/tools.rs`、`crates/aether-app/src/{server,main,lib}.rs`

**Step 1：先读清楚 8 个消费点**
`crates/aether-mcp/src/tools.rs:300-303` 的 `active_solid(state) -> Option<Arc<StoredSolidState>>` 被 8 处使用（`:561/:686/:760/:869/:1113/:1211/:1258/:1483`）。逐处记录"它到底要 `BRepSolid` 的什么"（名称、mesh、面/边、体积、STEP 字节、剖面、曲面分析……），写进 `T5.5.log`。

**Step 2：替换策略**
- `McpWorkspaceState.kernel` 改为 `AutoKernel`（`#[cfg(feature = "occt")]` 时；否则保持 `HybridGeometryKernel`）。
- 用一个窄接口取代 `active_solid`：
  ```rust
  struct SolidView { name: String, metrics: SolidMetricsContract, mesh: TessellatedSolidContract,
                     faces: Vec<FaceMetadataContract>, edges: Vec<EdgeMetadataContract>, step: Vec<u8> }
  fn active_view(state: &McpWorkspaceState) -> Option<Result<SolidView, String>>
  ```
  全部从 trait 的 6 个新方法取。
- **解析专属能力**（如 `aether-mcp/src/surfaces.rs` 的 SSI 曲面分析、`section.rs` 的精确剖面）在 OCCT 句柄上要么给出 `Err("… requires the analytic backend")`，要么用 `half_space` 布尔实现——**逐点决策并记录**，不得静默返回空。

**Step 3：测试**
- 默认（无 feature）：**既有 178 个测试全绿**，`aether-mcp` 行为不变。
- `--features occt`：新增 `crates/aether-app/tests/occt_mcp_smoke.rs`（文件首行 `#![cfg(feature = "occt")]`），走 `/api/evaluate` → `/api/snapshot/1/binary` → `/api/export/stp` 全链路，断言 STEP 含 `MANIFOLD_SOLID_BREP`、mesh 非空。
- 逐点判定的结论表（8 行）写进 `T5.5.log`：`行号 | 需要什么 | OCCT 能不能做 | 实现方式`。

**Step 4：门禁 + 提交**。

---

## T6 brief（导出往返门 —— 本项目最重要的新门禁）

**Files:** Create `crates/aether-app/tests/export_roundtrip_gate.rs`（首行 `#![cfg(feature = "occt")]`）、`crates/aether-app/tests/fixtures/faceted_whitelist.json`

**Step 1：6 特征组合 + 2 个负向对照**
```rust
#[test]
fn every_feature_combination_roundtrips_within_1e_9() {
    // 组合：box / box-bore / box-shell / box-fillet / box-chamfer / box-shell-fillet
    // 每个：build → solid_metrics.volume → write_step → read_step → solid_metrics.volume
    // 相对差 < 1e-9（契约 D6.2 的真门禁；R4 实测 STEP 往返 0~7.8e-15，可达）
    // 且 STEP 文本含 MANIFOLD_SOLID_BREP 或 BREP_WITH_VOIDS（不允许 FACETED_BREP）
}
#[test]
fn the_gate_would_have_caught_the_un_shelled_export() {
    // 负向对照：把抽壳件的 STEP 换成抽壳前父体的 STEP，断言门禁会发现（相对差 > 1e-9）
}
#[test]
fn a_faceted_export_is_rejected_unless_whitelisted() {
    // 契约 D6.2：FACETED_BREP 出现在 STEP 里 → 门禁失败
    // 白名单文件 faceted_whitelist.json **本阶段必须为空清单**（`{"entries": []}`），
    // 出现即失败；将来世界 2 迁移要加条目时，必须同时改 T6.5 的断言归属文档
}
```

**Step 2：跑确认失败 → 实现 → 跑通。**
**Step 3：提交。** `T6.log` 必须写"它具体能抓住哪一类缺陷"。

---

## T6.5 brief（断言归属 + OCCT 能力评估）

**Files:** `crates/aether-app/tests/`（只加 `#[cfg(feature="occt")]` 新文件与注释，**不改既有断言**）、`docs/evidence/T6.5.log`、`docs/evidence/T6.5_assertion_ownership.md`

1. 把 `PLAN_REVIEW_2.md` §5 的"既有测试冲突表"落成文档 `docs/evidence/T6.5_assertion_ownership.md`，逐文件写"跑哪个后端 / 为什么 / 若将来换后端要怎么改"。
2. 关键结论（照抄即可）：
   - `capability_boundary_eval.rs` **保持跑解析内核**（白盒测试，17 处 `get_solid`、`exact_brep` 面数断言），在文件头加注释说明"这是 fast-path 边界，不是产品内核"。
   - `shell_export_honesty.rs` 保持（P0-1 回归，解析后端）。
   - `catia_volume_regression.rs` / `spec_parameterization_eval.rs` / `fixtures` **本阶段不动**（世界 2 未迁移，基线不变）。
3. 新增 `crates/aether-app/tests/occt_capability_eval.rs`（`#[cfg(feature="occt")]`）：**逐条**在下表上重跑并断言"已修复"。**"审计的 6 个复现步骤"没有现成清单**（`capability_boundary_eval.rs` 里是 1 个 `#[test]` / 16 个标签，对不上"6"），所以以本表为准，`T6.5.log` 里写下实际条数 N：

| # | 复现什么 | 建什么 | OCCT 断言 | 负向对照 |
|---|---|---|---|---|
| 1 | 抽取壳导出写原体（审计 P0-1） | 100×80×50 开顶盒 shell -2 | `write_step` 后 STEP 体积 49792（1e-9）且不含 `FACETED_BREP` | 换成父体 STEP → 门禁必须失败 |
| 2 | 圆角是折面（审计 P0-3） | 100×80×50 盒、一条 80 mm 边 r=6 | 体积 == 400000−618.0533（1e-6）；`solid_mesh` 的法向数 > 2（不是 2 段棱柱） | 解析后端的同一调用仍返回 2 段近似（对照记录，不断言失败） |
| 3 | 凹圆角静默 no-op | 带凹边（L 形截面挤出）的体、r=2 | 体积必须减少 > 0.1 mm³；若 OCCT 报 `Err` 也接受但必须记录 | 空 selector → 必须 `Err` |
| 4 | 抽壳静默 no-op（契约 D4） | 开顶盒 -40 | 必须 `Err`（含 "changed nothing"） | -2 必须 `Ok` 且 49792 |
| 5 | 布尔不相交被静默截断（契约 D3） | 两个不相交立方体 union | `Err`（含 "disjoint" 与 "2"） | 面接触 union 必须 `Ok` 单实体 2000 |
| 6 | 无惯量（审计"grep inertia = 0"） | 100×80×50 盒 + 平移 +1000 | `Some(Iyy)` 与 4.4166666667e11 一致（1e-9）；解析后端同一调用为 `None` | — |
| 7 | 水密不可真判（契约 D6） | 封闭双壳抽壳件 | `is_watertight` **false**（文档已声明的假阴性）+ 导出往返 1e-9 仍过 | 单壳件必须 true |

4. 门禁：默认构建 **既有 178 全绿**；`--features occt` 下新测试全绿。

---

## T10b1 brief（feature 声明与传播）

**Files:** `crates/{aether-kernel,aether-app,aether-lang,aether-mcp}/Cargo.toml`、`crates/aether-kernel/src/{lib,auto_kernel}.rs`、根 `Cargo.toml`

1. `aether-kernel/Cargo.toml`：`aether-kernel-occt = { path = "…", optional = true }`，`[features] occt = ["dep:aether-kernel-occt"]`（**不加进 default**）。
2. `auto_kernel.rs` / `lib.rs`：整个 `AutoKernel` 用 `#[cfg(feature = "occt")]` 门住；feature 关闭时不存在该类型，产品路径与今天完全一致。
3. 四级传播：`aether-app/occt = ["aether-kernel/occt", "aether-mcp/occt", "aether-lang/occt"]`，每级依赖写 `default-features = false` + `features = ["occt"]`。
4. 验收：`cargo build -j 1 -p aether-kernel --no-default-features` 成功且 `cargo tree -p aether-kernel --no-default-features | grep -c cadrum` 为 0（`grep -c` 为 0 时退出码 1 → 写成 `test "$(… || true)" -eq 0`）。

## T10b2 brief（纯解析构建 + CI）

**Files:** `.github/workflows/ci.yml`、`docs/evidence/T10b2.log`

1. 验收（本机跑，不是只在 CI）：
   ```bash
   cargo build -j 1 -p aether-app --no-default-features
   test "$(cargo tree -p aether-app --no-default-features | grep -c cadrum || true)" -eq 0
   cargo build -j 1 -p aether-app --features occt
   ```
2. CI：rust job 增加 `OCCT_ROOT` 的获取步骤（优先 `actions/cache` 缓存解压后的 473 MB 目录；缓存不命中时用 `CADRUM_PREBUILT_URL` 或直接下载 37 MiB tarball 解压）、`timeout-minutes: 90`、cadrum 版本 pin 校验；**不要重复加 `Swatinem/rust-cache`（`ci.yml:23` 已有）**。
3. 再加一个 `--features occt` 的测试 job（默认 job 保持既有 178 全绿）。

---

## T11 brief（Lead 亲做）

1. 全量门禁（**两套**，默认套必须与今天一致）：
   ```bash
   cargo fmt --all -- --check
   cargo clippy -j 2 --workspace --all-targets -- -D warnings

   # 默认（无 occt）：既有 178 个测试必须全绿。
   # 注意 aether-kernel-occt 是 workspace 成员，默认构建会连带跑它自己的测试，
   # 所以这里按"既有测试名/文件"核对，不按总数核对。
   cargo test -j 1 --workspace

   # OCCT 路径：根 Cargo.toml 是虚拟 workspace，--features 必须落到具名 package
   cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt
   ```
2. 82 件重建 **不要求变**（世界 2 未迁移）：`cargo run -p aether-app -- --build-chassis exports/t11_chassis` 等三总装仍 `exit 0`，`FACETED_BREP` 仍 7/82（与 `catia_volume_regression.rs` 常量一致）。
3. `docs/evidence/T11.log` + 更新 `AETHER_CAD_PHASE9_14_REPORT.md` 之后的状态（spec 的 M15.7 标注已在本次修订里加过，无需重复）。

---

## Self-Review

**1. Spec 覆盖**：本计划覆盖 **M15.1**（T1+T10a+T10b1+T10b2）、**M15.2**（T5）、**M15.3**（T3+T4.5，按 D16 路由后是**真的**闭合）、**M15.4**（T6）。**未覆盖**：M15.5 干涉窄相（→ TB1）、M15.6 图纸（→ TB2）、**M15.7 82 件迁移（→ Phase 15C，见 §7）**。这是范围收缩，不是遗漏，理由有实测支撑。

**2. Step 粒度**：每个 Step 是一个动作（写测试 / 跑确认失败 / 实现 / 跑通 / 提交）。

**3. 类型一致性**：`OcctKernel`、`AutoKernel`、`BackendRef`、`BackendKind`、`FallbackRecord`、`FallbackReason`、`SolidMetricsContract`、`FaceIndex`/`EdgeIndex` 在首次出现的任务定义，后续只引用。6 个新 trait 方法全带默认 `Err`，`DeterministicMockKernel` 不需改。

**4. Review Focus**：5 条全部落到具体测试 —— #1 → T3 `fillet_r49_succeeds_and_r60_errors` + T5 `fillet_falls_back_to_analytic_self_healing_when_occt_errors`（**两处都用 100×100×50 板；解析侧回退值 ≈48（×0.98），不是 `<6`（那只对 100×80×6 薄板成立）**）；#2 → T3 `shell_collapse_is_an_error_not_a_success` + `shell_that_changes_nothing_is_rejected`；#3 → T2 `externally_tangent_tool_leaves_volume_exactly`；#4 → T2 `disjoint_union_is_reported_not_silently_truncated`；#5 → T5 `the_bridge_preserves_volume_within_1e_9`。

**5. 已知缺口（诚实声明）**
- **估时未经验证**；T1 完成后重估。
- T3 的临时取边逻辑由 **T4.5** 负责替换（`T3.log` 用 `// TEMP-SELECTOR:` 标注；T4.5 的出口判据是 `grep TEMP-SELECTOR|longest_top_edge_id` 无输出 + 双 selector 测试通过）。**Lead 在 T4.5 审查时逐条核对**。
- T5 的"混用后端"是本阶段最复杂的状态机；若 `T5.log` 里出现"某个组合无法自洽"，停下来找 Lead 改契约。
- `EdgeConvexity` 的实现方式（Err 还是探针推导）由 T4 决定；两种都可接受，但必须写进 `T4.log` 与 kernel 文档。
- CI 的 ubuntu 路径**仍未实跑**（契约 D13.2 给了方案，但没验证）。
- **波次 2 的并发上限是 3**（本机 free commit ≈9 GB）：批 1 = T2∥T3∥T4，批 2 = T2m∥T10a。不要一次起五个 cargo。

---

## 7. Phase 15C（本阶段不做，仅留设计）：82 件装配迁移

**为什么移出**：
1. 机制不同——装配构建器不经过 `GeometryKernelTrait`（`grep HybridGeometryKernel crates/aether-app/src/` = 0）。要改的是 `chassis.rs` / `porsche911.rs` / `turbofan_engine.rs` 里的 **9 个自由函数构造入口**（`make_box_brep` 9 处、`make_cylinder_brep` 41 处、`k_bool` 60 处、`extrude_polygon_exact` 3 处、`revolve_profile_brep` 32 处、`sweep_ybc_tube_brep` 5 处、`helix_spring_closed_ground_brep` 3 处、`hex_bolt_threaded_brep` 4 处、`solid_from_exact_brep` 4 处）+ 48 处 `BRepSolid` 引用。
2. 会撞上四条硬约束：不相交并集 `Err NotOne(n)`（`R2_boolean.log`）、`union(a,a)` 报错、`exact_brep_parts`/`has_exact_brep` 语义归零（会打红 `chassis_boundary_eval.rs`/`spec_parameterization_eval.rs`/两个 fixture）、弹簧/螺纹特征在 trait 上没有对应方法。
3. 价值不对齐：82 件里 chassis/turbofan **零** fillet/shell，porsche 只有 1 fillet + 1 chamfer。三个致命缺陷不在世界 2。
4. 装配级 STEP 的命名/层级 cadrum 给不了（`CADRUM_API_SURVEY.md` §2.10）→ 装配导出必须继续用解析 writer，或自研。

**15C 的建议做法**（不是本计划的承诺）：
- **C1** 先在 app 层引入 `PartBuilder`（薄封装 `AutoKernel`），把 9 个构造入口逐个替换，**只换不增**；每换一个跑 82 件体积对比（相对差 < 1e-6 才算过）。
- **C2** 按"FACETED 清单"逐个迁移：porsche 的 `01_Chassis_Monocoque`（chamfer）与 `21_Brake_Caliper_6Piston`（fillet）是最直接的价值点；chassis/turbofan 的 faceted 件要逐件定位根因（T13c 结论：多数死在 `Box ∪ capped-cylinder` 的 partial-cylinder 裁剪，属解析侧可修）。
- **C3** `ChassisPartRecord`/`ChassisBuildReport` 的字段语义先定义再迁移（`exact_brep_parts` 改成 `occt_parts`？`has_exact_brep` 改名？报告 JSON 是外部契约，改名要同步 4 个测试 + 2 个 fixture）。
- **C4** 装配 STEP：保留解析 writer 出装配结构；OCCT 只负责**每个零件的几何**（先 `write_step` 单件，再由解析 writer 组装）——这样两边职责不冲突。
- **估时**：C1 3–5 天、C2 5–8 天、C3 2–3 天、C4 2–3 天，另加 6 个测试文件与 2 个 fixture 的返工 2–3 天 → **14–22 天**（v1 写的 11–13 天偏低）。
