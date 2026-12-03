# Phase 15A：OCCT 内核接入与致命缺陷闭合 —— Subagent-Driven 执行计划

> **For agentic workers:** 本计划由 Lead 按"任务 → 子代理 → 审查者 → 合并"循环执行。每个任务的 brief 可直接复制给子代理。步骤用 `- [ ]` 勾选跟踪。
> **前置契约**：`docs/evidence/T15.0b_contract.md`（D1–D7 六个决策，已定，执行者不得改）
> **计划审查**：`docs/evidence/plan_review/PLAN_REVIEW.md`（12 条阻断项，本计划的修正依据）

**Goal:** 让 OCCT 成为一个可用的第二几何后端，用它闭合审计认定的三个致命缺陷（圆角是折面、抽壳导出写原体、无惯量），并建立"导出往返一致性"门禁，使这类缺陷以后不可能再悄悄存活。

**Architecture:** 新增 `aether-kernel-occt` crate，把全部 OCCT 调用关在这一个 crate 内。`OcctKernel` 用 `Mutex<HashMap<u64, Solid>>` 句柄表（`Solid` 是 `Send + !Sync`，这是唯一可行形态，见契约 D1）。`AutoKernel` 先试解析 fast path，失败/不支持时 fallback 到 OCCT 并记录结构化原因。OCCT 的 `Solid` 是构建与导出的权威；既有 `BRepSolid` 降级为网格与只读分析。桥接走 STEP/BRep 字节往返，不走网格。

**Tech Stack:** Rust 1.99.0、`cadrum = "=0.9.2"`（MIT 绑定 + 预编译静态 OCCT 8.0.0）、既有 `GeometryKernelTrait`、`cargo test -j 1`。

**Spec:** `docs/superpowers/specs/2026-12-03-phase15-industrial-kernel-design.md`

---

## Global Constraints（每个子代理必须遵守）

- **工具链**：`export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"`，Rust 1.99.0。
- **所有 cargo 命令 `-j 1`**：本机 commit 余量约 1.8 GB，默认并行度会让 rustc 以 `memory allocation of 2097152 bytes failed` 退出。这是环境约束，不是代码缺陷。
- **TMP/TEMP 必须是 Windows 路径**：`export TMP='G:\newcad\target\tmp' TEMP='G:\newcad\target\tmp'`。POSIX 路径会让 MSVC 链接器报 `LNK1104`。
- **`cadrum = "=0.9.2"`**（精确 pin，不允许 0.9.x 漂移），**不得启用 `source` feature**（本机无 cmake/ninja/cl）。
- **不得放宽任何既有断言或容差**。新增能力必须配负向对照测试。
- **不得让两套几何成为权威**：OCCT `Solid` 是构建与导出的唯一权威。
- **每次 fallback 必须记录结构化原因**，禁止静默降级。
- **OCCT 在 `Ok` 时也可能是错的**：`t=-40` 抽壳返回 `Ok` 且体积等于原实体（契约 D4）。凡 OCCT 操作成功，必须用**独立的量值不变量**（体积/bbox/往返一致）再验一次。
- 既有门禁必须保持绿：`cargo fmt --all -- --check`、`cargo clippy -j 2 --workspace --all-targets -- -D warnings`、`cargo test -j 1 --workspace`（基线 178 通过）。

## Review Focus（最容易漏、且最可能咬真实用户的五类输入；每条都已落到具体任务的测试）

1. **圆角半径超限**：真上限是相邻面尺寸，不是"板厚一半"。100×100×50 板的顶面边，r=49.9 成功、r=50 报 `Err(Fillet)`。测试必须用 **r=60 断言 Err** + **r=49 断言 Ok** 做正负对照。
2. **抽壳静默 no-op**：封闭盒 `-30` 报 `Err`，但**开顶盒 `-40` 返回 Ok 且体积不变**（契约 D4）。`apply_shell` 内部必须有"体积必须显著变化否则报错"的不变量。
3. **相切布尔**：所谓"相切"必须算准几何 —— 圆柱 r=10、轴心 x=110 才是对 100 宽基体的真外切（x=100 时实际嵌入 10 mm）。测试要断言体积**精确等于** 400000 且 `is_watertight`。
4. **非实体导出**：`write_step` 只接受实体；开放壳必须显式失败，不得写出语法合法但语义错误的文件。
5. **跨后端桥接丢几何**：解析后端建出的体交给 OCCT 继续加工后，体积必须保持（1e-9 相对），不得丢精度或丢拓扑。

---

## 执行协议（Lead 与所有子代理共同遵守）

### 每个子代理的工作方式

1. **独立 worktree**：Lead 为每个任务建 `git worktree add .worktrees/<task-id> -b task/<task-id>`。子代理只在该目录工作，**绝不写 `G:/newcad` 主树**。
2. **开工第一件事**：读 `docs/evidence/T15.0b_contract.md`（契约）与本任务 brief。
3. **TDD**：先写失败测试 → 跑它确认失败（贴真实输出）→ 实现 → 跑它确认通过 → 提交。
4. **一个任务一个 commit**，conventional message（`feat(kernel-occt): …` / `test(app): …`）。
5. **只 stage 自己改的文件**（`git add <path>`），绝不 `git add -A`。
6. **证据落盘**：`docs/evidence/<task-id>.log`，含失败测试的原始输出、通过后的计数、实测数字。
7. **不得触碰其他任务的写域**。若认为必须改别人的文件，停下来报告，由 Lead 改派。

### 每个任务后的审查（fresh reviewer）

Lead 派一个**没有参与实现**的子代理审查该任务的 diff。审查者必须：

- 跑一遍该任务声明的门禁命令，独立复现结果；
- 检查是否有断言被放宽、`#[ignore]`、硬编码通过值；
- 检查是否有"OCCT 返回 Ok 就认为对"的盲区（必须有自己的量值不变量）；
- 输出 `PASS` / `CHANGES_REQUIRED` + 具体问题。

**审查不通过则不进入下一波次。** Lead 负责把问题回传给实现者。

### Lead 的合并职责

- 每个任务审查通过后，Lead 在主树 `git merge --no-ff`，并跑一次**受影响范围**的门禁；
- 波次结束时跑一次全量门禁；
- 冲突由 Lead 解决，不得让子代理互相 rebase。

### 停损规则

| 情形 | 处理 |
|---|---|
| 冷构建复现失败（契约里的未验证项） | **停下来先解决环境**，不继续。记录 `cl.exe` 的真实报错。 |
| 某任务超过预估时间 2 倍仍未收敛 | 提交已完成部分，标 `PARTIAL`，Lead 评估是否拆分或改设计 |
| 发现契约 D1–D7 中任一条不成立 | **停止该任务**，报告 Lead，改契约后再继续 |
| 任务导致全量测试变红且 30 分钟内修不好 | `git revert` 该任务提交，标 `blocked`，继续其他任务 |
| OCCT 某个 API 行为与契约不符 | 记录实测，更新契约，**不得在代码里偷偷绕过** |

---

## 任务总表

写域互斥；同一写域同一时刻只能有一个 owner。

| ID | 交付物 | 依赖 | 写域 | 预估 | 波次 |
|---|---|---|---|---|---|
| **T0** | 契约决策记录 `T15.0b_contract.md` | — | `docs/evidence/` | 已完成 | — |
| **T1** | `aether-kernel-occt` crate：`Mutex` 句柄表 + 图元 + 模块骨架（boolean/io/features/topology/selector 全部 stub）+ `GeometryKernelTrait` 扩展（默认方法）+ 解析内核实现新方法 + 冷构建复现 | T0 | `crates/aether-kernel-occt/`、`crates/aether-contracts/src/lib.rs`、`crates/aether-kernel/src/{tessellator,lib}.rs`、根 `Cargo.toml` | 2–3 天 | 1 |
| **T2** | 布尔三运算（正确 DNF）+ STEP 读写出入 + `is_watertight`（sew 代理） | T1 | `crates/aether-kernel-occt/src/{boolean,io}.rs` | 1–2 天 | 2 |
| **T3** | fillet / chamfer / shell（向内）/ inertia（world-origin）| T1 | `crates/aether-kernel-occt/src/features.rs` | 2–3 天 | 2 |
| **T4** | OCCT 语义选择器引擎（10 谓词；`FromFeature` 显式 Err） | T1 | `crates/aether-kernel-occt/src/selector.rs` | 2–3 天 | 2 |
| **T10** | feature gate + `--no-default-features` 纯解析构建 + CI 缓存/超时 + 版本 pin | T1 | 根 `Cargo.toml`、`crates/aether-kernel*/Cargo.toml`、`.github/workflows/ci.yml` | 1 天 | 2 |
| **T5** | `AutoKernel` + 解析↔OCCT 桥 + fallback 记录 | T2,T3,T4 | `crates/aether-kernel/src/{auto_kernel,lib}.rs`、`crates/aether-kernel/Cargo.toml` | 3–4 天 | 3 |
| **T6** | 导出往返门（6 特征组合 + 负向对照） | T5 | `crates/aether-app/tests/` | 1–2 天 | 4 |
| **T7** | chassis 6A：3 个代表件 + `ChassisBuildReport` 新字段 + `all_watertight` 重定义 | T6 | `crates/aether-app/src/chassis.rs`（分区 A） | 2–3 天 | 5 |
| **T8** | chassis 6B：其余 30 件按子系统迁移；显式失败不静默跳过 | T7 | `crates/aether-app/src/chassis.rs`（分区 B） | 4–6 天 | 6 |
| **T9** | chassis 6C：下游消费者（`pose_export.rs`、mate/jounce、BOM、CATIA 基线） | T8 | `crates/aether-app/src/`（非 chassis.rs） | 3–4 天 | 7 |
| **T11** | 全量门禁 + CATIA 复验 + 基线重采 | T9,T10 | `docs/evidence/` | 1–2 天 | 8 |

**平行轨道 B（Phase 15B，可在波次 2 起任意时刻并行，写域与上面完全不重叠）**

| ID | 交付物 | 依赖 | 写域 | 预估 |
|---|---|---|---|---|
| **TB1** | 干涉窄相：任意三角网格-网格求交（BVH + 三角对 + 深度） | — | `crates/aether-assembly/src/` | 3–5 天 |
| **TB2** | 图纸最小闭环：HLR 视图 + 尺寸 + 标题栏 + DXF | — | `crates/aether-kernel/src/hlr_drafting.rs` + 新 `drawing.rs` | 5–8 天 |

### 依赖图与波次

```
T0 ──► T1 ──┬─► T2 ──┐
            ├─► T3 ──┼─► T5 ──► T6 ──► T7 ──► T8 ──► T9 ──► T11
            ├─► T4 ──┘                                      ▲
            └─► T10 ─────────────────────────────────────────┘

TB1 ─────────────────────────────►（可与 T1..T9 任意并行）
TB2 ─────────────────────────────►
```

| 波次 | 并行任务 | 说明 |
|---|---|---|
| 1 | **T1** | 地基。必须单独做，后续全部依赖它的模块骨架与句柄表 API |
| 2 | **T2 ∥ T3 ∥ T4 ∥ T10**（+ TB1/TB2 可插空） | 四者只依赖 T1 且写域是**不同文件**（T2→boolean/io，T3→features，T4→selector，T10→Cargo/CI）。**这是本计划唯一的真实并行点，必须用满** |
| 3 | **T5** | 需要 T2+T3+T4 都合并 |
| 4 | **T6** | 需要 T5 |
| 5 | **T7** | chassis 迁移第一步 |
| 6 | **T8** | chassis 迁移主体 |
| 7 | **T9** | 下游消费者 |
| 8 | **T11**（Lead 亲做） | 全量门禁 + CATIA |

> **为什么 T7/T8/T9 不能并行**：三者写域同一批文件（`chassis.rs` 及其下游），且 T8 的正确性依赖 T7 验证过的迁移模式。真实做法是**同一子代理连续做 T7→T8**，中间由 Lead 审查。

---

## T1 brief（可直接复制给子代理）

**Files:**
- Create: `crates/aether-kernel-occt/{Cargo.toml,src/lib.rs,src/primitives.rs,src/topology.rs,src/boolean.rs,src/io.rs,src/features.rs,src/selector.rs}`
- Modify: 根 `Cargo.toml`（members）、`crates/aether-contracts/src/lib.rs`、`crates/aether-kernel/src/tessellator.rs`、`crates/aether-kernel/src/lib.rs`
- Test: `crates/aether-kernel-occt/tests/{primitives.rs,send_sync.rs}`

**Interfaces:**
- Produces:
  - `pub struct OcctKernel { solids: Mutex<HashMap<u64, cadrum::Solid>>, next_id: AtomicU64 }`
  - `impl OcctKernel { pub fn new() -> Self }`
  - `impl GeometryKernelTrait for OcctKernel`（全部方法先返回 `Err("T<NN>: not implemented yet")`，除图元与 `solid_volume`）
  - 新增 trait 方法（**全部带默认 `Err` 实现**，不破坏 `DeterministicMockKernel`）：
    `fn solid_volume(&self, h: u64) -> Result<f64, String>`
    `fn is_watertight(&self, h: u64) -> Result<bool, String>`
    `fn inertia(&self, h: u64) -> Result<[[f64; 3]; 3], String>`
  - `mod topology` 提供 `edge_ids(&self, h) -> Result<Vec<u64>, String>`、`face_ids(...)`、`edge_geometry(...) -> Result<EdgeGeom, String>`（`{start, end, tangent}`）、`face_geometry(...) -> Result<FaceGeom, String>`（`{center, normal, area, surface_kind}`）；**id 仅在当前 solid 实例内有效**（见契约 D7）
- Consumes: `aether-contracts::GeometryKernelTrait`

**Step 1：先复现冷构建（契约里的未验证项）**

```bash
# 干净 target，验证 cadrum 在这台机器上能冷构建
CARGO_TARGET_DIR=G:/newcad/target/t1-cold cargo build -j 1 -p aether-kernel-occt
```
Expected: 成功，记录耗时与 `INCLUDE`/`LIB` 环境。**若失败，停止并报告 `cl.exe` 的完整报错**，不要继续后面的步骤。

**Step 2：写失败测试 `tests/send_sync.rs`**

```rust
fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn occt_kernel_is_send_and_sync() {
    assert_send_sync::<aether_kernel_occt::OcctKernel>();
}

#[test]
fn handle_table_survives_a_thread_boundary() {
    use aether_contracts::GeometryKernelTrait;
    let k = std::sync::Arc::new(aether_kernel_occt::OcctKernel::new());
    let k2 = std::sync::Arc::clone(&k);
    let h = std::thread::spawn(move || k2.create_box(10.0, 10.0, 10.0, "t").unwrap())
        .join().unwrap();
    let v = k.solid_volume(h).unwrap();
    assert!((v - 1000.0).abs() < 1e-9, "volume across threads: {v}");
}
```

**Step 3：跑它确认失败** → `cargo test -j 1 -p aether-kernel-occt --test send_sync`，期望编译失败。

**Step 4：实现**

- 句柄表：`remove` → 执行 → `insert`（契约 D1）。`solid_volume` 是只读，可以直接在 guard 内 `get` 后调 `volume()`（不需要移出）。
- `create_box` = `Solid::cube(DVec3::ZERO, DVec3::new(dx,dy,dz))`；`create_cylinder` = `Solid::cylinder(r, DVec3::new(0,0,height))` 再 `rotate` 到给定轴、`translate` 到 `center`。
- `topology`：`iter_edge().map(|e| e.id())`、`iter_face().map(|f| f.id())`；几何取 `start_point/end_point/start_tangent`、`center/area/surface()`。
- 解析内核 `HybridGeometryKernel` 实现新增的三个方法（`solid_volume` = 既有 `volume_mm3`；`is_watertight` = `is_watertight` 字段；`inertia` = 返回 `Err("analytic backend has no inertia; use the OCCT backend")`——**这是诚实的一步，不是偷懒**，AutoKernel 会据此 fallback 到 OCCT）。
- 各模块 stub 必须让 trait 的对应方法委派过去（这样 T2/T3/T4 只改自己的文件，不碰 `lib.rs`）。

**Step 5：跑通** → `cargo test -j 1 -p aether-kernel-occt`，期望 2 passed（含 `primitives.rs` 的 box/cylinder 精确体积到 1e-12）。

**Step 6：门禁 + 提交**

```bash
cargo fmt --all -- --check
cargo clippy -j 2 -p aether-kernel-occt -p aether-contracts -p aether-kernel --all-targets -- -D warnings
cargo test -j 1 --workspace        # 既有 178 必须仍全绿
git add crates/aether-kernel-occt crates/aether-contracts/src/lib.rs crates/aether-kernel/src Cargo.toml docs/evidence/T1.log
git commit -m "feat(kernel-occt): Mutex handle table, primitives, trait extension, module skeleton"
```

**汇报格式**：冷构建结果（耗时/环境/是否成功）· 新增 trait 方法清单 · 句柄表并发测试结果 · 既有 178 测试是否仍全绿 · 任何与契约不符的实测。

---

## T2 brief（布尔 + IO + 水密代理）

**Files:** Modify `crates/aether-kernel-occt/src/{boolean,io}.rs`；Test `crates/aether-kernel-occt/tests/{boolean_step,watertight}.rs`

**接口：** `fn boolean_op(...) -> Result<u64, String>`（委派 `boolean.rs`）；`write_step(&self, h) -> Result<Vec<u8>, String>`；`read_step(&self, bytes) -> Result<u64, String>`；`is_watertight(&self, h) -> Result<bool, String>`

**Step 1：DNF 三运算失败测试（必须三种都测）**

```rust
// 两个 10 mm 立方体，b 沿 +x 平移 7 mm：a=1000, b=1000, 重叠=300
fn pair(k: &OcctKernel) -> (u64, u64) {
    let a = k.create_box(10.0, 10.0, 10.0, "a").unwrap();
    let b = /* b = cube 10mm 平移 (7,0,0) */;
    (a, b)
}
#[test] fn subtract_gives_700()   { /* [1,-2,0] → 700.0 */ }
#[test] fn intersect_gives_300()  { /* [1,2,0]  → 300.0 */ }
#[test] fn union_gives_1700()     { /* [1,0,2,0]→ 1700.0 */ }
```
每个断言 `1e-9` 相对容差。**这是防止 34 处 chassis union 被静默变成 intersect 的唯一防线。**

**Step 2：跑确认失败。**

**Step 3：实现** —— 按契约 D3 的编码，`.build()`；`read_step` 校验返回恰好 1 个 `Solid`（否则 `Err`，不能取第一个）；`is_watertight` = `Solid::sew(solid.iter_face(), 1e-6).is_ok()`，并在文档注释写明"对多壳实体假阴性"（契约 D6）。

**Step 4：STEP 往返 + 相切测试**

```rust
#[test]
fn step_roundtrip_preserves_volume() { /* 误差 < 1e-12；STEP 含 MANIFOLD_SOLID_BREP 或 BREP_WITH_VOIDS，不含 FACETED_BREP */ }

#[test]
fn externally_tangent_tool_leaves_volume_exactly() {
    // 契约：真外切 = 圆柱轴心距基体面 = r。基体 x∈[0,100]，r=10 → 轴心 x=110
    let base = k.create_box(100.0, 80.0, 50.0, "base").unwrap();
    let cyl  = /* r=10, h=60, center=[110,40,-5], axis=+Z */;
    let out = k.boolean_op(base, cyl, BooleanSubtract, "tangent").unwrap();
    let v = k.solid_volume(out).unwrap();
    assert!((v - 400_000.0).abs() / 400_000.0 < 1e-9, "external tangency changed volume: {v}");
    assert!(k.is_watertight(out).unwrap());
}
```
（注意几何：**x=110 才是外切；x=100 会嵌入 10 mm**。）

**Step 5：门禁 + 提交**（命令同 T1 Step 6 的模式，scope 换成 `-p aether-kernel-occt`）。

---

## T3 brief（圆角 / 倒角 / 抽壳 / 惯量）

**Files:** Modify `crates/aether-kernel-occt/src/features.rs`；Test `crates/aether-kernel-occt/tests/fatal_defects.rs`

**Step 1：写 5 个测试（含 2 个正负对照）**

```rust
#[test]
fn fillet_is_a_true_arc() {
    // L=80 边 r=6：切除 = L*(r^2 - pi*r^2/4) = 618.0533...
}

#[test]
fn fillet_r49_succeeds_and_r60_errors() {
    // 正负对照：100x100x50 板，顶面边
    assert!(k.apply_fillet(plate, &top_edge_selector, 49.0, "r49").is_ok());
    let e = k.apply_fillet(plate, &top_edge_selector, 60.0, "r60").unwrap_err();
    assert!(e.contains("Fillet"), "expected Fillet error, got {e}");
}

#[test]
fn shell_is_inward_and_matches_the_analytic_volume() {
    // 契约 D4：bbox 不变 + 体积 == 49792.0
    // 同时断言 sew/is_watertight
}

#[test]
fn shell_on_a_closed_box_at_minus_30_errors() {
    // 封闭盒（无 open face）→ Err(Shell)。注意不能选开顶盒，那个是 Ok
}

#[test]
fn shell_that_changes_nothing_is_rejected() {
    // 契约 D4 的不变量：开顶盒 -40 会让 OCCT 返回 Ok 且体积不变 → 实现必须把它变成 Err
}

#[test]
fn inertia_is_about_world_origin_at_unit_density() {
    // 契约 D5：必须测一个平移过的盒子（平行轴），只测原点盒子会误通过
}
```

**Step 2：跑确认失败。**

**Step 3：实现**
- `apply_fillet(base, selector, r, tag)`：先由 T4 的 selector 解析出 `Vec<Edge::id()>`（**本任务阶段先用 `topology::edge_ids` + 一个临时"取最长的顶面边"逻辑**，T4 合并后换成真 selector；在 `T3.log` 里写明这个临时代码的位置与替换计划）。返回 `(handle, None)`；`Err(Fillet(_))` 原样透传。
- `apply_chamfer` 同理。
- `apply_shell`：传 `-thickness.abs()`；成功后**做体积不变量检查**：`|v_out - v_in| / v_in < 1e-6` 视为 no-op → `Err("shell changed nothing; OCCT returned the original solid")`；并校验 bbox 与输入一致（向内）。
- `inertia`：`DMat3` → `[[f64;3];3]`，文档写 world-origin / unit density。

**Step 4：门禁 + 提交**，并确认三个总装构建未受影响（`cargo test -j 1 --workspace` 仍 178+ 全绿）。

---

## T4 brief（OCCT 语义选择器）

**Files:** Modify `crates/aether-kernel-occt/src/selector.rs`；Test `crates/aether-kernel-occt/tests/selector.rs`

**Step 1：11 谓词的表驱动测试** —— 每个谓词至少一个正例、一个反例；`FromFeature` 断言返回 `Err` 且错误信息包含 `FromFeature` 与 `not supported`。

**Step 2：实现** —— 用 `topology.rs` 的几何访问器；`FromFeature` 显式 `Err`（契约 D7）。**不得返回空集合冒充"没选中"**。

**Step 3：门禁 + 提交**。同时在 `docs/evidence/T4.log` 里列出"每个谓词映射到哪个 OCCT 属性"，供 T3 把临时逻辑替换掉。

---

## T10 brief（feature gate + CI）

**Files:** Modify 根 `Cargo.toml`、`crates/aether-kernel-occt/Cargo.toml`、`crates/aether-kernel/Cargo.toml`、`.github/workflows/ci.yml`

**Step 1：失败测试** —— 在 `crates/aether-kernel-occt/tests/feature_gate.rs` 里断言 `cfg!(feature = "occt")` 与依赖条件编译一致；并跑
```bash
cargo build -j 1 --no-default-features -p aether-app     # 纯解析构建必须成功且不拉 cadrum
cargo tree -p aether-app --no-default-features | grep -c cadrum   # 期望 0
```

**Step 2：实现** —— `cadrum` 设为 optional，`[features] default = ["occt"]`，`occt = ["dep:cadrum"]`；`aether-kernel-occt` 的 target 在 `occt` 关闭时不编译（或用 `#[cfg]` 空壳 + 明确 `Err`）；CI 加 `Swatinem/rust-cache`（缓存 `~/.cargo` 与 `target`）、`timeout-minutes: 90`、`cadrum` 版本 pin 校验。

**Step 3：门禁 + 提交**，并在 `T10.log` 里记录两种构建的产物大小与耗时。

---

## T5 brief（AutoKernel + 桥）

**Files:** Create `crates/aether-kernel/src/auto_kernel.rs`；Modify `crates/aether-kernel/src/lib.rs`、`crates/aether-kernel/Cargo.toml`；Test `crates/aether-kernel/tests/auto_kernel.rs`

**Interfaces:**
- `pub struct FallbackRecord { pub feature: String, pub analytic_error: String, pub backend: &'static str }`
- `pub struct AutoKernel { analytic: HybridGeometryKernel, occt: OcctKernel, fallbacks: Mutex<Vec<FallbackRecord>> }`
- `pub fn fallbacks(&self) -> Vec<FallbackRecord>`（**返回 Vec，不返回 `&[..]`，契约 D2**）

**Step 1：测试（不得有占位符）**

```rust
#[test]
fn clean_box_goes_through_the_analytic_path_without_fallback() {
    let k = AutoKernel::new();
    let h = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let v = k.solid_volume(h).unwrap();
    assert!((v - 400_000.0).abs() / 400_000.0 < 1e-12);
    assert!(k.fallbacks().is_empty(), "plain box must not fall back: {:?}", k.fallbacks());
}

#[test]
fn fillet_falls_back_to_occt_and_records_why() {
    // 必须真的走到 OCCT，且 fallbacks() 有 1 条，analytic_error 非空
}

#[test]
fn the_bridge_preserves_volume_within_1e_9() {
    // 解析后端建体 → 桥到 OCCT → 读回体积；与解析体积相对差 < 1e-9
    // 这是 spec M15.2 的出口判据，不是可选项
}

#[test]
fn selector_failure_falls_back_with_a_recorded_reason() {
    // FromFeature → OCCT 也 Err → 必须记录，不得静默返回空
}
```

**Step 2：实现桥（契约外的设计选择，二选一并在 `T5.log` 说明理由）**
- **方案 B1 双后端同构**：每个图元/特征两边都建，解析只做查询 fast path。简单，但内存翻倍、且"两边都建"意味着建失败要处理两条路径。
- **方案 B2 字节桥**：解析 `BRepSolid` → 既有 `StepPart21Writer` 出 STEP → `cadrum::read_step`。精度需实测（预期 1e-15 量级，但**跨后端**未验证过）。
- 默认推荐 **B2**：它复用既有 writer，且"能导出"本来就是第 15 阶段的目标能力；把误差测出来写进 log。

**Step 3：门禁 + 提交**。

---

## T6 brief（导出往返门 —— 本项目最重要的新门禁）

**Files:** Create `crates/aether-app/tests/export_roundtrip_gate.rs`

**Step 1：6 特征组合 + 负向对照**

```rust
#[test]
fn every_feature_combination_roundtrips_within_1e_6() {
    // 组合：box / box-bore / box-shell / box-fillet / box-chamfer / box-shell-fillet
    // 每个：build → volume → write_step → read_step → volume → 相对差 < 1e-6
}

#[test]
fn the_gate_would_have_caught_the_un_shelled_export() {
    // 负向对照：把抽壳件的 STEP 换成抽壳前父体的 STEP，断言门禁会发现（相对差 > 1e-6）
}
```

**Step 2：跑确认失败 → 实现 → 跑通。**

**Step 3：提交**。这个门禁是审计 P0-1 的永久防线，`T6.log` 里要写明"它具体能抓住哪一类缺陷"。

---

## T7 / T8 / T9 brief（chassis 迁移，必须同一子代理连续做）

**T7（6A）**：迁移 3 个代表件 —— 纯盒体件、圆柱孔系件、多轴铸件 —— 到 `AutoKernel`；`ChassisBuildReport` 加 `fallback_count: usize` 与 `occt_parts: usize`（**注意：`faceted_parts` 字段不存在，不要用**）；按契约 D6 重定义 `all_watertight` 并在字段注释与 `main.rs` 输出里写明。**每件迁移必须先在 `T7.log` 记录迁移前/后的体积，相对差 < 1e-6 才算成功。**

**T8（6B）**：其余 30 件按子系统（车身/前悬/后悬/转向/制动/紧固件）分批迁移。**任何一件建不出来必须让构建失败并列出该件**，不得静默跳过。特别留意 `k_bool` 的 `ERR_NO_OP_BOOLEAN` 守卫（`|dV| < 1e-3` 报错）——OCCT 对合法退化布尔可能返回 no-op，迁移后要判断是"真 no-op"还是"守卫过严"，并在 `T8.log` 记录调整依据。

**T9（6C）**：`pose_export.rs`（48 处 `BRepSolid` 消费点中的其余部分）、mate/jounce 扫掠、BOM、CATIA 基线脚本的输入格式。

---

## T11 brief（Lead 亲做）

1. 全量门禁：`cargo fmt --all -- --check`、`cargo clippy -j 2 --workspace --all-targets -- -D warnings`、`cargo test -j 1 --workspace`（期望 ≥ 178 + 新增）。
2. 82 件重建：三总装 `exit 0`、`watertight=true`、逐件导出往返 < 1e-6。
3. CATIA 复验：
```bash
PY=G:\tools\catia-v5-mcp-server\.venv\Scripts\python.exe
for a in chassis turbofan porsche911; do
  $PY scripts/catia_run_all.py --assembly $a --part-timeout 90 --max-restarts 3
done
$PY scripts/catia_volume_baselines.py
```
期望 82/82 `OK`；若仍有失败件，逐件记录原因，不得放宽容差。
4. 基线重采 + `docs/evidence/T11.log` + 更新 `AETHER_CAD_PHASE9_14_REPORT.md` 之后的状态。

---

## Self-Review

**1. Spec 覆盖**：本计划覆盖 spec 的 M15.1（T1+T10）、M15.2（T5）、M15.3（T3）、M15.4（T6）、M15.7 的 chassis 部分（T7–T9+T11）。**未覆盖**：M15.5 干涉窄相（→ TB1）、M15.6 图纸（→ TB2）、turbofan/porsche 总装迁移、draft 拔模、变半径圆角。这些是独立计划/独立里程碑。

**2. Step 粒度**：每个 Step 是一个动作（写测试 / 跑确认失败 / 实现 / 跑通 / 提交）。T3 的 5 个测试各自对应契约的一条决策或审计的一条复现步骤。

**3. 类型一致性**：`OcctKernel`、`AutoKernel`、`FallbackRecord`、`solid_volume`、`is_watertight`、`inertia`、`fallbacks() -> Vec<FallbackRecord>`、`topology::{edge_ids,face_ids,edge_geometry,face_geometry}`、`write_step`、`read_step` 在首次出现的任务定义，后续只引用。所有新增 trait 方法带默认 `Err` 实现，`DeterministicMockKernel` 不需改。

**4. Review Focus**：5 条全部落到具体测试 —— #1 → T3 `fillet_r49_succeeds_and_r60_errors`；#2 → T3 `shell_that_changes_nothing_is_rejected`；#3 → T2 `externally_tangent_tool_leaves_volume_exactly`；#4 → T2 `step_roundtrip_preserves_volume` + T6 负向对照；#5 → T5 `the_bridge_preserves_volume_within_1e_9`。

**5. 比例**：本计划约 400 行，含 13 个任务 brief。每个 brief 给签名、断言、命令，不给实现体（`T3` 的 fillet 实现只描述"用 topology 取边 id → 调 fillet_edges → 透传 Error"）。

**已知缺口（诚实声明）**
- **冷构建可复现性未确认**（契约的未验证项）——T1 第一步就是要解决它，解决不了则整个计划停住。
- `T3` 的 fillet/chamfer 在 T4 合并前需要临时的"取边"逻辑，会有一小段代码在 T4 后被替换；`T3.log` 必须标注位置。
- `T5` 的桥方案（B1 双后端同构 vs B2 字节桥）尚未定，由 T5 执行者按实测选择并记录；若 B2 的跨后端误差 > 1e-6，必须回到 Lead 改设计，不得调宽容差。
- T7–T9 共 11–13 天，是本次估算中最不可靠的部分（`chassis.rs` 3204 行、34 union / 27 subtract、48 处下游消费点）。
