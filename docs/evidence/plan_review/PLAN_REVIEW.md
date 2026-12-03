# Phase 15A 实施计划可行性评审（PLAN_REVIEW）

- **评审对象**：`docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md`（下称 plan，行号用 `plan:NNN`）
- **对照 spec**：`docs/superpowers/specs/2026-12-03-phase15-industrial-kernel-design.md`
- **评审方式**：不读代码点头，全部结论来自**真实编译 / 真实运行**。探针 crate 复用 `target/spike-occt` 的 warm target（`CARGO_TARGET_DIR=G:/newcad/target/spike-occt/target`，`-j 1`，未触碰 `crates/`、`apps/`、plan/spec）
- **证据目录**：`G:/newcad/target/review/`
  - `probe/`：探针源码（`src/bin/probe_behaviour.rs`、`src/bin/probe2_watertight.rs`、`tests/actual_api.rs`、`tests/send_pass.rs`、`tests/send_sync_mutex_pass.rs`、`tests/send_sync_fail.rs`）
  - `probe-compile-fail/`：预期编译失败的探针（`src/bin/plan_assumed_api.rs`、`tests/send_sync_fail.rs`）
  - `probe_behaviour.log` / `probe2_watertight.log` / `probe_pass.log` / `compile_fail_plan_assumed.log` / `compile_fail_send_sync.log`
- **未提交 git**，未修改产品树。

---

## 1. 结论（Verdict）

**不能按现稿执行（NO as written），但架构本身成立——属于「必须修计划，不是换方案」。**

单条最重要原因：**Task 1 的核心数据结构直接编译不过**。`aether-contracts` 的 `GeometryKernelTrait` 声明为 `Send + Sync`（`crates/aether-contracts/src/lib.rs:237`），而 `cadrum::Solid` 只实现了 `Send`、**故意没有实现 `Sync`**（`cadrum-0.9.2/src/ffi.rs:223-236` 原注释：*"Sync is intentionally NOT implemented"*），plan 又把它塞进 `RefCell<Vec<Solid>>`（`plan:101`，RefCell 本身也 `!Sync`）。我实际编译得到 E0277，`impl GeometryKernelTrait for OcctKernel` 无法成立。附带同源问题：Task 4 的 `AutoKernel` 又用了 `RefCell<Vec<FallbackRecord>>`（`plan:359`），同样 `!Sync`；而且 `fallbacks(&self) -> &[FallbackRecord]`（`plan:319`）在 `Mutex` 方案下也返回不了裸切片。

好消息：**这个架构有诚实解，而且我已编译+跑通**——把 `Solid` 放进 `Mutex<HashMap<u64, Solid>>` 句柄表（`Solid: Send`，`Mutex<T>: Sync where T: Send`），`OcctKernel` 即可实现 `Send + Sync`，跨线程实测可用（`probe_pass.log`）。不需要 `thread_local`，也不需要 actor，更不该放宽 trait bound（`aether-lang` 以 `&dyn GeometryKernelTrait` 使用该 trait，放宽会伤到既有调用方，见 §5.4）。

除此之外还有 5 处会直接卡住执行或让验收测试判错的问题（§2、§4），其中 **plan 五个断言行为里有三个与 OCCT 实际行为不符**。修完 §6 的修订任务表后可以执行。

---

## 2. 阻断性发现（Blocking findings）

### B1（最致命）Task 1：`OcctKernel` 按 plan 的写法无法实现 `GeometryKernelTrait`

- **位置**：`plan:101`（"定义 `OcctKernel` 持有一个 `RefCell<Vec<cadrum::Solid>>` 句柄表"）；`plan:46`（"`impl GeometryKernelTrait for OcctKernel`"）
- **计划假设**：`RefCell<Vec<Solid>>` 可以满足 trait 的 `Send + Sync` 超 trait。
- **实际**：
  1. `cadrum::Solid` **不是 `Sync`**。`Solid` 内含 `cxx::UniquePtr<ffi::TopoDS_Solid>`；`cxx` 的 `UniquePtr<T>: Sync` 要求 `T: Sync`（`cxx-1.0.205/src/unique_ptr.rs:139`），而 cadrum 只 `unsafe impl Send for TopoDS_Solid`，**没有** `Sync`（`cadrum-0.9.2/src/ffi.rs:234-236`）。
  2. `RefCell<Vec<Solid>>` 不是 `Sync`（`RefCell<T>: !Sync`）。
- **证据（编译器原文，`compile_fail_plan_assumed.log`）**：
  ```
  error[E0277]: `RefCell<Vec<Solid>>` cannot be shared between threads safely
     --> src\bin\plan_assumed_api.rs:57:30
  57 | impl GeometryKernelTrait for OcctKernel {
     |                              ^^^^^^^^^^ `RefCell<Vec<Solid>>` cannot be shared between threads safely
     = help: within `OcctKernel`, the trait `Sync` is not implemented for `RefCell<Vec<Solid>>`
     = note: if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` instead
  note: required by a bound in `GeometryKernelTrait`
  23 | trait GeometryKernelTrait: Send + Sync {
     |                                   ^^^^ required by this bound in `GeometryKernelTrait`
  ```
  ```
  error[E0277]: `*const cxx::void` cannot be shared between threads safely
     --> tests\send_sync_fail.rs:38:19
  38 |     assert_sync::<Solid>();
     = help: within `occt::ffi::ffi_bridge::TopoDS_Solid`, the trait `Sync` is not implemented for `*const cxx::void`
     = note: required for `cxx::unique_ptr::UniquePtr<occt::ffi::ffi_bridge::TopoDS_Solid>` to implement `Sync`
     = note: required because it appears within the type `Solid` (cadrum-0.9.2/src/occt/solid.rs:47)
  ```
- **已实测的修复（`probe_pass.log`，全部 PASS）**：
  ```rust
  struct OcctKernelFixed { solids: Mutex<Vec<Solid>> }
  fn assert_send_sync<T: Send + Sync>() {}
  assert_send_sync::<OcctKernelFixed>();          // PASS
  // 跨线程 create_box + solid_volume 实测 PASS（tests/send_sync_mutex_pass.rs）
  ```
  `Solid: Send` 单独断言也 PASS（`tests/send_pass.rs`）。
- **修复**：Task 1 改为 `solids: Mutex<HashMap<u64, Solid>>`（或 `Mutex<Vec<Option<Solid>>>`）。因为 cadrum 的几何操作都 `consume self`（`fillet_edges(&self,...) -> Result<Solid>` 等），实现模式是：锁内 `remove`/`take` 出 `Solid` → 解锁执行 → 锁内 `insert` 新 `Solid`。**`RwLock` 不够**（需要可变移出），必须 `Mutex`。同时 Task 4 的 `AutoKernel` 同样改 `Mutex<Vec<FallbackRecord>>`，`fallbacks()` 改成 `Vec<FallbackRecord>`（clone）或返回 `MutexGuard`，不能返回 `&[..]`。

### B2 Task 2：`Solid::boolean(...)` 返回的是惰性表达式 `Boolean<Solid>`，不是 `Solid`；且 union / intersect 的 DNF 编码写错

- **位置**：`plan:190`（"`boolean_op` 用 `cadrum::Solid::boolean([&a, &b], [1, -2, 0])` 处理 subtract、`[1, 2, 0]` 处理 union、`[1, -2, 0]` 配合交换处理 intersect"）
- **实际签名**：`fn boolean<'a>(solids: impl IntoIterator<Item=&'a Self>, clauses: impl IntoIterator<Item=i64>) -> Boolean<Self>`（`cadrum-0.9.2/src/traits.rs:764`）；必须 `.build() -> Result<Solid, cadrum::Error>` 或 `.build_vec() -> Result<Vec<Solid>, Error>`。
- **证据（编译器）**：
  ```
  error[E0308]: mismatched types
   17 |     let _solid: Solid = Solid::boolean([&a, &b], [1, -2, 0]);
      |                 -----   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ expected `Solid`, found `Boolean<Solid>`
  ```
- **DNF 语义实测（`probe_behaviour.log` §7，两个 10 mm cube，b 沿 +x 平移 7 mm，a=1000、b=1000、重叠=300）**：
  | clauses | 实测体积 | 语义 |
  |---|---|---|
  | `[1,-2,0]` | **700.000** | a AND NOT b（subtract）✓ |
  | `[1,2,0]` | **300.000** | a AND b（**intersect**）——plan 说这是 union，**错** |
  | `[1,0,2,0]` | **1700.000** | a OR b（**union**）——plan 没写 |
- **后果**：plan 的 `[1,2,0] 处理 union` 会把 34 处 chassis union 静默变成 intersect。更糟的是 **Task 2 的 3 个测试只测 subtract**（`plan:144-180`），这个 bug 在 Task 2 全绿、到 Task 6 chassis 才炸（或更坏：不炸但零件体积错）。`Solid::boolean` 的 DNF 定义在 `cadrum-0.9.2/src/common/boolean.rs` 与 `src/ffi.cpp:561-575`：每个 `0` 结尾的 clause = take(正文字号) 减 avoid(负文字号)，多个 clause 之间是并集。
- **修复**：subtract `[1,-2,0]`、intersect `[1,2,0]`、union `[1,0,2,0]`；`.build()`；并补一个三运算的体积测试（不能只测 subtract）。

### B3 Task 3：plan 的测试调用签名与真实 trait 不匹配（编译不过），且缺少「语义选择器 → OCCT 拓扑」映射任务

- **位置**：`plan:229`（`k.apply_fillet(cube, edge, 6.0, "f6")`）、`plan:242`、`plan:252`（`k.apply_shell(cube, top, 2.0, "shell")`）、`plan:268`；Interfaces 声称 "Produces: `impl GeometryKernelTrait::apply_fillet` / ..."（`plan:214`）
- **真实 trait 签名**（`crates/aether-contracts/src/lib.rs:263-269, 314-320`）：
  ```rust
  fn apply_fillet(&self, base_handle: u64, selector: &SemanticSelectorContract,
                  radius_mm: f64, feature_tag: &str)
      -> Result<(u64, Option<SelfHealingWarningContract>), String>;
  fn apply_shell(&self, base_handle: u64, open_faces: &SemanticSelectorContract,
                 thickness_mm: f64, feature_tag: &str) -> Result<u64, String>;
  ```
  而 plan 测试传的是裸 `u64` 边/面，并 `unwrap()` 成 `u64`。
- **证据（编译器）**：
  ```
  error[E0308]: mismatched types
   95 |     let filleted = k.apply_fillet(cube, edge, 6.0, "f6").unwrap();
      |                      ------------       ^^^^ expected `&SemanticSelectorContract`, found `u64`
  ```
  （另有 `Option<SelfHealingWarningContract>` 的返回类型不匹配。）
- **缺失任务**：`SemanticSelectorContract` 有 11 个谓词变体（`NormalParallel`/`AxisExtreme`/`WithinSphere`/`SurfaceKind`/`EdgeConvexity`/`EdgeParallel`/`FromFeature`/`AdjacentToFaces`/`AreaRange`/`And`/`Or`/`Not`，`crates/aether-contracts/src/lib.rs:74-110`）。解析后端有 `crates/aether-kernel/src/selector.rs` 的 `evaluate_selector` 对应实现，**OCCT 后端完全没有对应实现**，plan 也没有这个任务。`FromFeature` 依赖 face provenance，cadrum 只对 boolean 暴露 `iter_history()`，不暴露 feature 标签，**无法实现**，必须显式 `Err` 并在上层记录 fallback 原因。
- **修复**：① Task 3 的测试改用**inherent 测试辅助方法**（如 `fillet_edge(handle, edge_id, r)` / `shell_open_face(handle, face_id, t)`），或直接构造 `SemanticSelectorContract`；② 新增独立任务「Selector engine for OCCT」，把谓词映射到 `Face::surface()/center()/area()`、`Edge::start_point()/end_point()/start_tangent()`，`FromFeature` 明确 `Err`；③ 明确 `first_top_edge`/`first_top_face` 返回**稳定 id**（`Edge::id()`/`Face::id()`，u64），因为 `Mutex` 句柄表下裸引用不能逃出锁。

### B4 Task 3 断言行为 #2 事实错误：40 mm 圆角在 100×100×50 板上**不会**返回 `Err`

- **位置**：`plan:237-244`（`fillet_radius_larger_than_face_errors_instead_of_producing_garbage`，"a 40 mm fillet on a 50 mm plate must be rejected"）
- **实测（`probe_behaviour.log` §2，`probe2_watertight.log` §E）**：
  ```
  r=  25 -> Ok   volume=486587.385  (removed 13412.615)
  r=  40 -> Ok   volume=465663.706  (removed 34336.294)   <-- plan 期望 Err
  r=  45 -> Ok   volume=456543.128
  r=  49 -> Ok   volume=448474.099
  r=49.9 -> Ok   volume=446563.928
  r=  50 -> Err  Fillet("radius=50 does not fit the local geometry ...")
  r=  60 -> Err
  ```
  r=40 的切除体积 = `100 × (1600 − π·1600/4)` = 34336.294，与解析解完全一致——这是一次**正确**的圆角，不是垃圾实体。
- **原因**：这个板是 100×100×50，圆角边在顶面，半径上限是侧面的 50 mm 高（r<50 可行），不是 50/2。plan 把"审计里解析内核 R40 失败"的数值直接搬到了 OCCT，前提就错了。
- **修复**：负向测试改 `r = 60.0`（或 `50.0`），并断言 `matches!(err, cadrum::Error::Fillet(_))`；另加一个 r=49 成功的正对照。

### B5 Task 3 断言行为 #3 事实错误：30 mm 抽壳在 50 mm 块上**不会**返回 `Err`（且 OCCT 存在"静默 no-op"的 P0-1 同类风险）

- **位置**：`plan:262-269`（`shell_thicker_than_half_the_wall_errors`，"30 mm shell on a 50 mm block must be rejected"）
- **实测（`probe_behaviour.log` §3，`probe2_watertight.log` §C/D）**：顶面开孔时 30 mm 在几何上**可行**（底壁 30，侧壁 30，内腔 40×20×20）：
  ```
  open-top 100x80x50:
  t= +2 -> Ok  volume=53776.047  bbox=[-2,-2,-2]-[102,82,50]   (向外长！)
  t= -2 -> Ok  volume=49792.000  bbox=[0,0,0]-[100,80,50]       (向内空心，精确解析值)
  t= +30 -> Ok volume=1232389.342
  t= -30 -> Ok volume=384000.000                                <-- plan 期望 Err
  t= -40 -> Ok volume=400000.000 faces=11                       <-- 静默返回原实体！
  closed box (no open face):
  t= -30 -> Err Shell("... result contains no solid")           <-- 只有这种才 Err
  t= +30 -> Ok volume=1783407.015
  ```
- **两个独立问题**：
  1. plan 的 30 mm 负向测试选错了几何（顶面开孔时可行），断言必失败；
  2. **更严重**：`t=-40`（超过半壁厚）时 OCCT 返回 `Ok` 且体积恰好等于原实体 400000 —— 这正是审计 P0-1 "抽壳导出原体"的同类**静默错误**。plan 的 Review Focus #2 假设"OCCT 会拒绝不可行抽壳"，只对封闭壳成立。
- **修复**：负向对照改为**封闭盒**（无 open face）`-30.0` → `Err(Shell)`；并在 `apply_shell` 里加不变量：`Ok` 结果体积必须与输入体积有显著差异（或 bbox 不变 + 体积差 > 阈值），否则报错——防止把静默 no-op 当成功。

### B6 Task 2 断言行为 #4 事实错误：所谓"相切"工具实际嵌入 10 mm，体积必然改变

- **位置**：`plan:167-180`（`tangent_tool_leaves_the_base_untouched`，工具圆柱 `create_cylinder(10.0, 60.0, [100.0, 40.0, -5.0], [0,0,1])`）
- **实测（`probe_behaviour.log` §4）**：圆柱半径 10、轴心在 x=100，实际覆盖 x∈[90,110]，**嵌入基体 10 mm**，减掉半个圆柱：
  ```
  subtract -> Ok volume=392146.018366  (400000 − 7853.981634；半个圆柱解析值 = 7853.981634)
  ```
  plan 断言 `|v−400000|/400000 < 1e-9` 必失败。
- **修正几何后（`probe2_watertight.log` §A，轴心 x=110，真正外切）**：
  ```
  volume=400000.000000000  faces=7  clean->(399999.9999999999, 6)
  sew(faces,1e-6)->Ok  mesh->Ok  STEP MANIFOLD_SOLID_BREP=true
  ```
  断言可以实现，但必须把工具坐标改成 `[110.0, 40.0, -5.0]`。
- **修复**：改测试几何；并在注释里写明"外切 = 轴心距面 = r"。

### B7 `is_watertight` 没有可用的 cadrum API；plan 说的"clean() 成功 + 单一闭合壳判定"无法照做

- **位置**：`plan:190`（"`is_watertight`（OCCT 侧用 `clean()` 成功 + 单一闭合壳判定）"）、Task 2 测试 `plan:179`、Task 6 `plan:460`（`report.all_watertight`）
- **实际**：cadrum 0.9.2 **没有** watertight/closed 谓词。实测（`probe2_watertight.log`）：
  - `clean()` 在 2 层壳的封闭空心实体上**成功**（`clean -> Ok((64384.0, 12))`）→ `clean()` 与是否水密无关；
  - 唯一近似可用的代理是 `Solid::sew(solid.iter_face(), 1e-6)`：单壳实体 OK（外切实体、开顶抽壳都 OK）；但**封闭空心实体（2 个 shell）返回 `Err(Sew("result contains more than one shell"))`** → 假阴性。
- **修复（三选一，必须写进计划）**：① 给 cadrum 提 PR 暴露 `BRep_Tool::IsClosed`/`BRepCheck_Analyzer`（最诚实，但要等上游）；② 15A 内接受 `sew` 启发式，并**明确记录**"对多壳实体假阴性"的限制（Task 2 的测试实体都是单壳，可用）；③ 15A 去掉 `is_watertight`，改用"导出→重读→体积一致"作为水密代理（但这和 Task 6 的 `all_watertight` 语义冲突，需要同步改 ChassisBuildReport 的语义）。

### B8 Task 4/5：`AutoKernel` 缺少「解析↔OCCT 表示桥」，Task 4 的测试是占位符，且 Files 漏了 Cargo.toml

- **位置**：`plan:319`（`FallbackRecord`/`fallbacks`）、`plan:346-353`（`both_backends_agree...` 里全是 `/* 解析后端的 cube */` 占位注释）、`plan:359`（`AutoKernel` 持有两个内核）、Task 5 `plan:388-395`（组合里 `/* box minus cylinder */` 等占位）
- **问题**：`AutoKernel` 的测试/门禁流程是：`create_box` 走解析 fast path 得到 handle → `apply_fillet` 解析失败 → 回退 OCCT。但 OCCT 内核**从未见过这个实体**：没有桥接，OCCT 无法对解析 handle 做 fillet/写 STEP。spec §3.2/M15.2 明确要求 STEP/BRep 桥，plan 的 Self-Review 却声称 Task 4 覆盖 M15.2——**不成立**。
- **附带缺口**：
  - Task 4 Files（`plan:312-315`）没有 `crates/aether-kernel/Cargo.toml`（要加 `aether-kernel-occt` 依赖）；
  - Task 1 Files（`plan:39-42`）没有 `crates/aether-contracts/src/lib.rs`（只在 commit 命令里出现）；
  - `HybridGeometryKernel` 没有实现新增的 `solid_volume`（默认返回 `Err`）→ AutoKernel 的解析 fast path 每次量体积都会 fallback，Task 4 测试 1（`fallbacks().is_empty()`）必失败。plan 必须显式给解析内核实现这些新方法。
- **修复**：二选一并写进计划：① **双后端同构**（每个图元/特征两边都建，解析只做查询 fast path，OCCT 做权威与导出）——简单、内存翻倍；② **桥接**（解析 `BRepSolid` → STEP bytes → `cadrum::read_step`；反向用 `write_step`）。桥接精度需单独验证（本次未实现，列为未验证项）。

### B9 缺少 spec M15.1 明确要求的 feature gate / `--no-default-features` / CI 任务

- **位置**：Task 1 `plan:50-61`（Cargo.toml 无 `[features]`，`cadrum` 为无条件依赖）；Task 7 `plan:491-516`（只跑本地门禁，无 CI 改动）
- **spec 要求**：M15.1 出口判据含"feature gate；CI 构建"与"`--no-default-features` 仍能构建"（spec:161）；§6 缓解措施含"CI 缓存 `~/.cargo` 与 target""提供 `--no-default-features` 的纯解析构建""CI 里锁定 cadrum 版本，不自动升级"（spec:177-179）。
- **实际**：`aether-kernel` 里已有一个空 feature `occt-sys = []`（`crates/aether-kernel/Cargo.toml:13`）但无人使用；plan 的 `cadrum = "0.9"` 允许 0.9.x 漂移，与 spec 的"锁定版本"相反；`.github/workflows/ci.yml` 是 `ubuntu-latest` 的 fmt/clippy/test，新增 OCCT 依赖后 CI 会冷下载/编译预编译 OCCT（Linux 有预编译包，见 cadrum release `x86_64_unknown_linux_gnu`），plan 没有任何 CI 改动或缓存策略。
- **修复**：新增独立任务：`cadrum` 设为 optional + default feature；提供 `--no-default-features` 纯解析构建；CI 增加缓存与 `cargo test --workspace` 超时；版本 pin `=0.9.2`。

### B10 Task 6 规模严重低估：3204 行 / 33 个零件构造器 / 34 次 union / 下游 48 处 `BRepSolid` 消费者

- **位置**：`plan:441-481`（一个 Task 完成 chassis 迁移）
- **实测仓库事实**：
  - `crates/aether-app/src/chassis.rs` = **3204 行**（plan 说 2,629 行，数据已过期）；
  - `BuiltChassisPart` 实例 **33 个**（grep 34 含结构体定义），与 plan 的 33 一致；
  - 布尔调用：`BooleanUnion` **34** 次、`BooleanSubtract` **27** 次；`make_box_at` 39 处、`make_cylinder_brep` 31 处、`k_bool` 64 处；
  - `BRepSolid` 在 `aether-app` 内被引用 **48** 处，横跨 `chassis.rs`、`pose_export.rs`、`porsche911.rs`、`turbofan_engine.rs`；
  - `ChassisBuildReport`（不是 plan 说的 `BuildReport`）字段里有 `exact_brep_parts`、`all_watertight`，**没有 `faceted_parts`**（plan:461 的测试字段不存在，编译不过）；
  - `k_bool` 内部有 `ERR_NO_OP_BOOLEAN` 守卫（`chassis.rs:568-585`，`|dV| < 1e-3` 即报错）——OCCT 对相切/退化布尔可能合法返回 no-op，迁移后这个守卫语义会变，可能把合法件判失败。
- **结论**：这不是一个任务，至少拆成 3 个（见 §6）。plan 自己在"已知缺口"（`plan:532`）也承认，但只建议"先迁 3 个代表件"——那只是 Task 6 的第一步，不是全部。

### B11（非阻断，但会静默错）`inertia()` 的参考点与单位 plan 没有写清

- **位置**：`plan:272-280`（`inertia_matches_the_analytic_box`）
- **实测（`probe_behaviour.log` §6）**：`cadrum::Solid::inertia() -> DMat3` 返回的是**关于世界原点**、**单位密度（mass = volume）** 的惯量张量，已含平行轴项：
  ```
  box 100x80x50 at origin: Ixx = 1186666666.666667  (= corner-origin 解析值，rel 2.0e-16；不是 centroid 296666666.666667)
  box translated +1000x:   Iyy = 441666666666.666565 (= world-origin+平行轴，rel 2.8e-16；不是 centroid 4.17e8)
  centered box:            Ixx = 296666666.666667 (= centroid)
  ```
- **后果**：plan 的测试（盒子在原点）**会通过**，但 plan 从未声明参考点；AutoKernel/M15.2 的"两后端结果一致"、以及未来转子动力学使用会踩坑。另外没有密度参数——需要 kernel 层乘密度。
- **修复**：接口文档写死"world origin, unit density"；补一个平移盒子的测试（Iyy 必须随平移按平行轴变化）；`AutoKernel` 若与解析后端比较惯量，必须同参考点。

### B12（非阻断，但验收测试会漏掉错误）`shell` 正负号语义未定义，plan 的抽壳测试无法区分"向外长"和"向内空心"

- **实测（`probe_behaviour.log` §3）**：`cadrum` 的 `shell(t, faces)`：**正数向外长**（`+2` → bbox `[-2,-2,-2]–[102,82,50]`，体积 53776.047）；**负数向内空心**（`-2` → bbox 不变，体积 49792.000 精确解析值）。
- plan 的 `apply_shell` 把 `thickness_mm` 正数直接透传（`plan:292`），Task 3 测试 `hollow < solid*0.2` 对两种符号都成立（53776 和 49792 都 < 80000），**测试抓不到"零件整体大 2 mm"这个真实缺陷**；Task 5 的 volume-only 门禁同样抓不到。
- **修复**：`apply_shell` 语义定义为"向内抽壳"→ 传 `-thickness_mm`；测试断言 bbox 不变 **且** 体积等于解析值 49792（100×80×50、2 mm、开顶）。

---

## 3. API 验证表（plan 的每个 cadrum 调用）

| # | plan 中的调用 | cadrum 0.9.2 实际 | 判定 |
|---|---|---|---|
| 1 | `Solid::cube(DVec3, DVec3)`（plan:101） | `fn cube(corner0: DVec3, corner1: DVec3) -> Solid`（traits.rs:534） | **PASS** |
| 2 | `Solid::cylinder(f64, DVec3)`（plan:101） | `fn cylinder(r: f64, height: DVec3) -> Solid`（traits.rs:536） | **PASS** |
| 3 | `Solid::sphere / cone / torus`（spec 图元） | `sphere(f64)`、`cone(f64,f64,DVec3)`、`torus(f64,f64,DVec3)`（traits.rs:535-538） | **PASS** |
| 4 | `solid.rotate(...)` / `translate(...)`（plan:101） | inherent：`rotate(self, axis_origin, axis_direction, angle)`、`translate(self, DVec3)` | **PASS** |
| 5 | `solid.volume()`（plan:101） | `fn volume(&self) -> f64`（traits.rs:556） | **PASS** |
| 6 | `Solid::boolean(solids, clauses)`（plan:190） | 返回 **`Boolean<Self>`**，非 `Solid`；需 `.build()` / `.build_vec()`（traits.rs:764，common/boolean.rs） | **FAIL（需 `.build()`）** |
| 7 | subtract `[1,-2,0]`（plan:190） | 实测 = a AND NOT b，体积 700 | **PASS** |
| 8 | union `[1,2,0]`（plan:190） | 实测 = a AND b（**intersect**，300） | **FAIL（union 应为 `[1,0,2,0]`）** |
| 9 | intersect `[1,-2,0]` 交换（plan:190） | 错；intersect 是 `[1,2,0]`（300） | **FAIL** |
| 10 | `Solid::write_step(solids, writer)`（plan:190） | 关联函数 `fn write_step<'a,W>(solids: impl IntoIterator<Item=&'a Self>, writer:&mut W) -> Result<(),Error>`（traits.rs:778） | **PASS** |
| 11 | `Solid::read_step(reader)`（plan:190） | 关联函数 `fn read_step<R:Read>(reader:&mut R) -> Result<Vec<Solid>,Error>`（traits.rs:774） | **PASS**（注意返回 `Vec`，plan 的 `read_step -> u64` 需校验恰 1 个，否则 `NotOne`） |
| 12 | `solid.fillet_edges(f64, edges)`（plan:290） | `fn fillet_edges<'a>(&self, radius: f64, edges: impl IntoIterator<Item=&'a Edge>) -> Result<Self,Error>`（traits.rs:644） | **PASS** |
| 13 | `solid.chamfer_edges(f64, edges)`（plan:291） | 同上，`-> Result<Self,Error>`（traits.rs:657） | **PASS** |
| 14 | `solid.shell(f64, faces)`（plan:292） | `fn shell<'a>(&self, thickness: f64, open_faces: impl IntoIterator<Item=&'a Face>) -> Result<Self,Error>`（traits.rs:630） | **PASS（签名）**；但正数=向外长，plan 未定义符号语义 → **语义 FAIL** |
| 15 | `offset` / `sew`（spec §3.1） | `offset(&self, f64, faces) -> Result<Self,Error>`（traits.rs:729）；`sew(faces, tolerance) -> Result<Self,Error>`（traits.rs:716） | **PASS** |
| 16 | `solid.inertia() -> DMat3`（plan:293） | `fn inertia(&self) -> DMat3`（traits.rs:564）；**关于世界原点、单位密度**（ffi.cpp:685-708 已含平行轴） | **PASS（签名）**；参考点未写入 plan → 语义需补 |
| 17 | `solid.clean()`（plan:190） | `fn clean(&self) -> Result<Self,Error>`（traits.rs:581） | **PASS** |
| 18 | `iter_edge()` / `iter_face()`（plan:294） | 存在，返回 `impl Iterator<Item=&Edge/Face>`（traits.rs:545-547） | **PASS** |
| 19 | `Face::center()`（plan:294） | `fn center(&self) -> DVec3`（traits.rs:477） | **PASS** |
| 20 | `Edge::start_point()/end_point()`（plan:294） | `fn start_point/end_point(&self) -> DVec3`（traits.rs:319-321） | **PASS** |
| 21 | `Solid: Clone`（plan 的 `cube.clone()`） | `impl Clone for Solid`（occt/solid.rs:523）——**深拷贝**（`deep_copy`），face TShape id 会变 | **PASS**（注意 id 稳定性） |
| 22 | `cadrum::Error::{Fillet,Shell,Chamfer,Offset,NotOne}`（plan:290-293） | 全部存在（common/error.rs:1-50） | **PASS** |
| 23 | `is_watertight`（plan:190） | **cadrum 无此 API**；`clean()` 与封闭性无关；`sew` 代理对多壳假阴性 | **FAIL（无实现路径，需新增/改方案）** |
| 24 | `RefCell<Vec<Solid>>` 句柄表（plan:101） | `Solid: Send + !Sync`，`RefCell: !Sync` → 无法 impl `Send+Sync` trait | **FAIL（E0277，改 `Mutex`）** |
| 25 | `RefCell<Vec<FallbackRecord>>` + `fallbacks()->&[..]`（plan:319/359） | 同样的 `!Sync`；`&[..]` 与 `Mutex` 不兼容 | **FAIL** |

---

## 4. 五个断言行为 vs 实测（Test-behaviour table）

| # | plan 的断言 | 实测（证据） | 断言是否正确 |
|---|---|---|---|
| 1 | 盒子一条边 fillet r6，切除 = `L(r²−πr²/4)`，1e-9（plan:222-234） | 选到 L=100 的顶边：切除 **772.566612**，解析 **772.566612**，rel **1.307e-13**；面数 6→7；STEP `MANIFOLD_SOLID_BREP=true`、`FACETED_BREP=false`（`probe_behaviour.log` §1） | **正确（PASS）** |
| 2 | 50 mm 厚板上 40 mm fillet 必须 `Err`（plan:237-244） | **r=40 → Ok**，体积 465663.706（切除 34336.294 = 解析值）；r=49.9 Ok；**r≥50 才 Err**（`probe_behaviour.log` §2、`probe2_watertight.log` §E） | **错误（必失败）**；改用 r=60 或 r=50 |
| 3 | 50 mm 块上 30 mm 抽壳必须 `Err`（plan:263-269） | 顶面开孔：**+30 → Ok**（体积 1,232,389，向外长）；**−30 → Ok**（384,000，内腔 40×20×20）；封闭盒 −30 才 `Err`；另实测 **−40 → Ok 且体积 = 原实体 400000（静默 no-op）**（`probe_behaviour.log` §3/§3b、`probe2_watertight.log` §C/D） | **错误（必失败）**；负向对照改封闭盒 −30，并加 no-op 守卫 |
| 4 | 相切圆柱 subtract 体积不变且水密（plan:167-180） | plan 的"相切"工具轴心 x=100、r=10 实际嵌入 10 mm → 体积 **392146.018**（切除半个圆柱 7853.982）→ 断言失败；把轴心改 x=110（真外切）后：体积 **400000.000000000**、7 面、`clean`→6 面、`sew`→Ok、STEP `MANIFOLD_SOLID_BREP=true`（`probe_behaviour.log` §4、`probe2_watertight.log` §A） | **错误（几何错，必失败）**；改坐标后成立 |
| 5 | 抽壳件 STEP 往返体积 1e-6，且 STEP 仍含 `MANIFOLD_SOLID_BREP`（spec:68、plan:247-260） | 开顶抽壳：`t=-2` → 30,154 B，`MANIFOLD_SOLID_BREP=true`、`BREP_WITH_VOIDS=false`、`FACETED_BREP=false`、`CLOSED_SHELL=true`，往返 rel **0.0**；`t=+2` → 73,120 B，同标志，往返 rel **7.983e-15**。**但**封闭空心壳（无开孔）STEP 是 `BREP_WITH_VOIDS=true`、`MANIFOLD_SOLID_BREP=false`（`probe_behaviour.log` §5、`probe2_watertight.log` §F） | **对开顶抽壳正确（PASS）**；若未来支持封闭空腔，不能断言 `MANIFOLD_SOLID_BREP` |

---

## 5. 结构性问题

### 5.1 任务顺序：基本拓扑序对，但缺前置「设计决策」和 4 个必要任务

Task 1→2→3→4→5→6→7 的依赖方向没问题，但：

- **缺 Task 0（设计决策，最先做）**：句柄表模型（`Mutex<HashMap<u64,Solid>>`）、`shell` 正负号、`inertia` 参考点/密度、`is_watertight` 策略、`read_step` 多实体的处理、`Solid::Clone` 深拷贝导致 id 变化、selector→拓扑映射范围。这些决定影响 Task 1–6 的全部接口，plan 现在把它们散落在实现步骤里，执行者会边写边改。
- **缺 Task 2.5 / 3.5：OCCT 的 `SemanticSelectorContract` 实现**（见 B3）。这是 `apply_fillet`/`apply_shell`/`query_selector` 三个 trait 方法能否"诚实实现"的前提；`FromFeature` 必须显式 `Err` 并计入 fallback。
- **缺桥接任务**（见 B8）：解析 `BRepSolid` ↔ OCCT `Solid`（STEP 或 BRep 字节），Task 4/5 都依赖它。
- **缺 CI/feature gate 任务**（见 B9）。
- **缺 `HybridGeometryKernel` 实现新 trait 方法的任务**（`solid_volume`/`is_watertight`/`inertia`），否则 AutoKernel 的解析 fast path 无法工作（Task 4 测试 1 必失败）。

### 5.2 Trait 兼容性（已核实，不是风险）

- `grep -rn "impl GeometryKernelTrait for" crates/` 只有两个实现者：
  - `DeterministicMockKernel`（`crates/aether-contracts/src/lib.rs:334`）
  - `HybridGeometryKernel`（`crates/aether-kernel/src/tessellator.rs:151`）
- 给 trait **增加带默认实现的新方法**（`solid_volume`、`is_watertight`、`inertia`、`write_step`、`read_step` 等）不会破坏任何现有实现者——两者都无需改一行即可编译；`DeterministicMockKernel` 已经依赖既有默认方法（如 `apply_chamfer`，`lib.rs:270-279`）。
- 但该 trait 被当作 `&dyn GeometryKernelTrait` 使用（`crates/aether-lang/src/evaluator.rs:45`），**新增方法必须保持 object-safe**（不能有泛型参数/`impl Trait` 参数）；plan 列出的新方法都是 object-safe，可以。
- **真正的风险不是编译兼容，而是语义**：默认 `Err` 意味着 `HybridGeometryKernel` 不实现新方法时，AutoKernel 每次 `solid_volume`/`is_watertight` 都会"fallback"，产生虚假的 fallback 记录并让 Task 4 测试 1 失败。plan 必须补"给解析内核实现新方法"。

### 5.3 过大的任务（必须拆）

- **Task 3**（5 个行为 + 错误映射 + 3 个几何谓词辅助函数）≈ 2–3 天；加上 selector 映射（B3）后必须拆成 3A（fillet/chamfer/shell/inertia + 负向对照）与 3B（selector engine）。
- **Task 6**（chassis 迁移）是最大的执行风险：3204 行、33 个构造器、34 union/27 subtract、48 处 `BRepSolid` 消费者、`ChassisBuildReport` 字段与 plan 不一致、`k_bool` 的 `ERR_NO_OP_BOOLEAN` 守卫语义变化。建议拆成：
  - 6A：3 个代表件（盒体、圆柱孔系、多轴立柱）+ 报告字段（`fallback_count`、`occt_parts`）+ `all_watertight` 语义；
  - 6B：其余 30 件按子系统（悬架/转向/车架）分批；
  - 6C：下游消费者（`pose_export.rs`、mate/jounce、CATIA 基线、BOM）。
- **Task 7** 建议拆出"CI 与 feature gate"独立任务（B9），不要和 CATIA 复验混在一个任务里。

### 5.4 估计与最可能失败的任务

plan 的"每个 Task 是一个可执行步骤"粒度对 agent 驱动**总体偏粗**：Task 1/2 合理，Task 3/4/6 需要多次"写→测→改"循环。

最可能失败的 3 个：
1. **Task 6（chassis 迁移）**——规模 + 下游 `BRepSolid` 消费者 + `k_bool` 守卫语义 + CATIA 基线，任何一个都会让"2 passed"变成连环失败。
2. **Task 4（AutoKernel + 桥接）**——plan 只有调度，没有表示桥；handle 空间（解析 u64 vs OCCT u64）、fallback 记录、解析侧新方法全缺，测试 3 还是占位符。
3. **Task 3（致命缺陷闭合）**——三个断言行为里两个事实错误、trait 签名不匹配、selector 缺失、shell 符号语义未定义；"5 passed"当前不可能达到。
   次高风险：**Task 1**——`Send+Sync` 数据结构（已证伪）+ 本机 cold build 环境（见 §7）。

---

## 6. 修订任务表（Revised task list）

| id | 交付物 | 依赖 | 写域（workspace-relative） |
|---|---|---|---|
| **T0** | 设计决策记录（`docs/evidence/T15.0b_contract.md`）：`Mutex<HashMap<u64,Solid>>` 句柄表、`shell` 向内语义、`inertia` world-origin/unit-density、`is_watertight` 策略、selector 映射范围、clone/id 稳定性；附编译探针（`Send+Sync` 断言） | — | `docs/evidence/`（不改产品代码） |
| **T1** | `aether-kernel-occt` crate + 图元 + `Mutex` 句柄表 + `GeometryKernelTrait` 扩展（默认方法）+ 解析内核实现新方法；`crates/aether-contracts/src/lib.rs`、根 `Cargo.toml` | T0 | `crates/aether-kernel-occt/`、`crates/aether-contracts/`、`Cargo.toml` |
| **T2** | 布尔（subtract/intersect/union 三种 DNF 编码 + 测试）+ STEP 往返 + `is_watertight`（按 T0 选定策略） | T1 | `crates/aether-kernel-occt/` |
| **T3** | fillet/chamfer/shell（向内）/inertia + 修正后的负向对照（fillet r=60；shell 封闭盒 −30；真外切 x=110） | T2 | `crates/aether-kernel-occt/` |
| **T4** | **新增**：OCCT selector engine（11 谓词；`FromFeature` 显式 Err） | T1、T3 | `crates/aether-kernel-occt/` |
| **T5** | `AutoKernel` + 解析↔OCCT 桥（双后端同构或 STEP/BRep 桥，T0 定）+ fallback 记录（`Mutex`，`fallbacks() -> Vec`）+ `aether-kernel/Cargo.toml` 依赖 | T2、T3、T4 | `crates/aether-kernel/` |
| **T6** | 导出往返门（6 组合 + 负向对照），`AutoKernel` 强制 OCCT 导出 | T5 | `crates/aether-app/tests/` |
| **T7** | chassis 6A：3 个代表件 + `ChassisBuildReport` 新字段（`fallback_count`/`occt_parts`）+ `all_watertight` 语义 | T6 | `crates/aether-app/src/chassis.rs`（分区） |
| **T8** | chassis 6B：其余 30 件按子系统迁移；显式失败不静默跳过 | T7 | `crates/aether-app/src/chassis.rs` |
| **T9** | chassis 6C：下游消费者（`pose_export.rs`、mate/jounce、CATIA 基线、BOM） | T8 | `crates/aether-app/src/` |
| **T10** | **新增**：feature gate（`cadrum` optional + default feature）、`--no-default-features` 纯解析构建、`cadrum = "=0.9.2"` pin、CI 缓存/超时 | T1 | `Cargo.toml`、`crates/aether-kernel*/Cargo.toml`、`.github/workflows/ci.yml` |
| **T11** | 全量门禁 + CATIA 复验 + 证据（含基线重采） | T9、T10 | `docs/evidence/` |

---

## 7. 未能验证的内容（What I could not verify）

1. **cold build 的 18 分钟/可复现性**：spike 的 warm target 可用（本次全部探针复用它，未再花 18 分钟）。但我曾因探针 crate 的 `Cargo.lock` 与 spike 不同触发 `cadrum` build script 重跑，**`cl.exe` 编译 `ffi.cpp` 失败（exit code 2，无诊断输出）**（证据：`G:/newcad/target/spike-occt/target/debug/build/cadrum-ba83ca1b0596e7d8/{output,stderr}`）。因此"首次构建 18m24s"这条我**未能独立复现**；而 plan 的 Task 1 会在 workspace 的**冷 target**（`G:/newcad/target`，其中无 OCCT 缓存）里首次构建。建议 T1 明确记录 T15.0 成功构建时的 MSVC 环境（`INCLUDE`/`LIB` 或 VS dev shell），或首次构建复用 `CARGO_TARGET_DIR=target/spike-occt/target` 并固定 `Cargo.lock` 里的 `cc`/`cxx`/`cadrum` 版本。
2. **`is_watertight` 的最终实现**：cadrum 无公开 API；`sew` 代理对多壳假阴性；要真实现需改 cadrum（PR/FFI），本次未做。
3. **解析↔OCCT 桥的精度**：未实现桥，未测 `BRepSolid → STEP → cadrum::read_step` 的往返误差（spec 声称 2.9e-16 是 OCCT↔OCCT，不是跨后端）。
4. **Task 6 实际迁移**：未动 `chassis.rs`（评审禁止修改产品树），未在 OCCT 下重建 33 件，未测 `k_bool` 的 `ERR_NO_OP_BOOLEAN` 在 OCCT 下的触发率。
5. **CATIA 复验**：未运行（需要 CATIA 实机/会话）；只确认了 `scripts/catia_run_all.py --assembly chassis/--part-timeout/--max-restarts`、`scripts/catia_volume_baselines.py` 与 `G:/tools/catia-v5-mcp-server/.venv/Scripts/python.exe` 存在。
6. **CI（ubuntu）**：未实际跑 GitHub Actions；只确认 Linux 预编译 OCCT 资产存在（`x86_64_unknown_linux_gnu`，20.7 MB）。
7. **178 个既有测试**的基线数未重跑（会触发 workspace 构建）；`cargo test -j 1 --workspace` 在当前环境下的耗时/内存未验证。
8. **多实体布尔/`NotOne` 行为**：只测了 2 实体、结果单实体的场景；chassis 的 disjoint union（`NotOne(n)`）未测。
9. **`draft` / 变半径圆角**：cadrum 无对应 API（`fillet_edges` 只有等半径，traits.rs:644；无 draft），与 spec §7 的待确认项一致，本次未展开。
10. **`Solid::clean()` 后 face id / history 的稳定性**（selector 依赖）未测。

---

## 8. 一句话给执行者

先做 T0 的 5 个决策（`Mutex` 句柄表、`shell` 向内、`inertia` world-origin、`is_watertight` 策略、selector 范围），再改 plan 的 3 个错误断言（fillet r40、shell 30、tangent 坐标）和 2 个错误 DNF 编码（union/intersect），补 4 个缺失任务（selector、桥、CI/feature、解析内核新方法），把 Task 6 拆成 3 个——之后这份计划才是可执行的。

---
---

# 追加：§7 未验证项的收口（Lead 补齐）

> **说明**：执行本评审的子代理在写总结前两次中断，但它把每一次实测都落盘在 `target/review/`。Lead 已把这批日志复制进本目录（`R1_attempt*.log`、`R2_boolean.log`、`R3_ids.log`、`R4_bridge.log`、`R6_workspace_test.log` 及 `r1_attempt*.sh`、`r6_workspace_test.sh`），并亲自补跑 R6、补写本节。**下面每个结论都指向已提交的日志，不是推测。**

## 9. §7 十条未验证项的补充结论

| # | §7 原文 | 结论 | 证据 / 关键数字 |
|---|---|---|---|
| 1 | cold build 的 18 分钟/可复现性 | **已解决（且有可复制配方）** | 干净 target + 预置 `OCCT_ROOT=<解压后的 OCCT 目录>`：**1m54s，EXIT=0**（`R1_attempt3_clean.log`，target=`r1-cold2`）。不预置 `OCCT_ROOT`：构建脚本会从 GitHub 下载 473 MB 预编译 OCCT，**不是挂死而是慢** —— 实测 600 s 只解压出 194 MB（≈0.32 MB/s，填满 473 MB 约需 24 min），即原 18m24s 那次就是这条路径（`R1_attempt1.log` 与 `R1b_download.log`）。**`cl.exe` exit 2 未复现**：`CC/CXX/INCLUDE/LIB` 全部未设置也能编，`cc` crate 自行找到 MSVC。 |
| 2 | `is_watertight` 的最终实现 | **已否定"有更好实现"，接受契约 D6** | cadrum 未暴露 `BRepCheck`/`IsClosed`/壳数（`CADRUM_API_SURVEY.md` §2.1/§2.4）；`sew` 对多壳 `Err("result contains more than one shell")`；无法从 `iter_face()` 分出壳。→ `sew` 单壳代理 + 导出往返门 = 唯一可行组合。**漏检类型**：多壳（内腔）假阴性、自交壳假阳性。 |
| 3 | 解析↔OCCT 桥的精度 | **已解决，且桥是单向的** | 解析→OCCT：盒 `rel_err 2.91e-16`、带孔盒 `6.04e-12`（面积 2.74e-5）（`R4_bridge.log` [A]）。OCCT→解析：**全部静默失败** —— `StepPart21Parser::parse_stp_to_solid` 对 6 种 OCCT 输出（盒/孔/圆角/倒角/抽壳/锥台）都返回 `Ok` 但 `volume=0, faces=0, watertight=false`；封闭双壳件写 `BREP_WITH_VOIDS` 时返回 `Err`。**结论：OCCT 体不能回填 `BRepSolid`，必须新建 `cadrum::Solid::mesh → TessellatedSolidContract` 通道。** |
| 4 | Task 6 实际迁移（chassis 33 件 / `k_bool` 触发率） | **仍不可验证，但机制已被证伪** | 构建器不经过 `GeometryKernelTrait`（`grep HybridGeometryKernel crates/aether-app/src/` = 0）；见 §10.2 M1。另：R2 实测**不相交并集 `build()` 返回 `Err NotOne(n)`**，chassis 34 个 union 中若有不相交并集，迁移后会直接失败（`R2_boolean.log`）。 |
| 5 | CATIA 复验 | **仍不可本地验证（需要 CATIA 会话 + 82 件重建）** | 属 T11 的运行时步骤；本次未执行。 |
| 6 | CI（ubuntu） | **仍不可验证，且新增一个必须先解决的问题** | 未跑 Actions。新增事实：首次构建要从 GitHub 下载 473 MB 预编译 OCCT（实测 ≈0.32 MB/s → ~24 min，`R1b_download.log`）→ CI 必须用 `CADRUM_PREBUILT_URL` 指向镜像、或把 `OCCT_ROOT` 目录（473 MB）做成 artifact/缓存。`build.rs:24,35` 支持 `OCCT_ROOT`，`build.rs:206` 支持 `CADRUM_PREBUILT_URL`。 |
| 7 | 178 个既有测试基线 | **已解决** | `cargo test -j 1 --workspace`：**178 passed, 0 failed，102 s**（warm target，`R6_workspace_test.log`）；最慢两套 43.76 s / 31.52 s。 |
| 8 | 多实体布尔 / `NotOne(n)` | **已解决（见 §9.1）** | `R2_boolean.log`。这是 T2/T8 必须写进代码的硬行为。 |
| 9 | `draft` / 变半径圆角 | **已否定** | cadrum 全 crate 无 `draft`（`CADRUM_API_SURVEY.md` §2.2）；`fillet_edges` 只吃单个 `f64`，无变半径入口（§2.3）。→ 只能"显式 `Err` + fallback 到解析后端"，或 `loft(ruled=true)` 近似。DSL 真的会传非零 draft（`crates/aether-lang/src/evaluator.rs:553`；`docs/challenge_exam/models/probe_draft.aether` 传 `draft = 1.5`）。**但 chassis 的 3 处 `extrude_polygon_exact` 全部 `draft_deg = 0.0`**（`chassis.rs:873/1388/1674`）。 |
| 10 | `clean()` 后 face id / history 稳定性 | **已解决（见 §9.2）** | `R3_ids.log`。 |

### 9.1 R2 实测：布尔多实体行为（`R2_boolean.log`）

两 10 mm 立方体，`b` 沿 +x 平移；`build()` 返回单实体，`build_vec()` 返回多实体：

| 场景 | `build()` | `build_vec()` |
|---|---|---|
| 不相交 union（2 体） | **`Err NotOne(2)`** | `Ok len=2`，`[1000,1000]` |
| 不相交 union（3 体） | **`Err NotOne(3)`** | `Ok len=3` |
| 面接触 union（`b` 在 `[10,20]`） | `Ok 2000`（单实体，10 面） | `Ok len=1` |
| 重叠 union（重叠 300） | `Ok 1700` | `Ok len=1` |
| `union(a, a)` 完全重复 | **`Err Boolean("BOPAlgo_CellsBuilder reported errors")`** | `Err` |
| 三体链式 union（部分重叠） | `Ok 1800` | `Ok len=1` |
| 不相交 subtract（真 no-op） | `Ok 1000`（**成功，体积不变**） | `Ok len=1` |
| subtract 被完全吃掉（空结果） | **`Err NotOne(0)`** | `Ok len=0` |
| 顺序 `((a+b)+c)` 且块不相交 | **第 1 步就 `Err NotOne(2)`** | — |

**对计划的硬约束**：
1. `boolean_op` 必须走 `build_vec()`，并对 `len != 1` 给出**结构化错误**（含实体个数），不能取第一个。
2. chassis 式"不相交并集"在 OCCT 上**必然失败**；世界 2 迁移必须先做"bbox 重叠预检"或改写模型语义。
3. `union(a,a)` 报错 → 迁移时"重复实体"要先去重，否则 chassis 里若有同件叠合会炸。
4. subtract 完全吃掉是 `Err NotOne(0)`，不是"体积为 0 的成功" → `k_bool` 的 `ERR_CATASTROPHIC_OVERCUT` 守卫在 OCCT 上要走 `Err` 分支。

### 9.2 R3 实测：id 语义与稳定性（`R3_ids.log`）

- face/edge id = `TopoShape` 裸堆地址（例如 `2565258114176`），**u64**。
- **同一构造跑两次：face id 集合不相等、顺序也不相等**。
- **`Solid::clone()`（深拷贝）：0/6 个 face id 重叠**。
- **`clean()` 在未变更的图元上：6/6、12/12 完全保持**。
- **`clean()` 在 fillet 结果上：0/7 —— `clean()` 会重编号**。
- `fillet_edges` 后 `iter_history()` 有 6 对 `[post_id, src_id]`，post 6/6 在结果面集合内、src 6/6 在输入面集合内；未改动的面有 2/6 保留原 id。
- → **id 只能作"同一 `Solid` 实例、同一版本内"的临时键**。任何 `clone`/布尔/特征操作/`clean` 之后必须重新枚举；跨实例比较 id 无意义。契约 D7 要按此改写。

### 9.3 R4 实测：桥（`R4_bridge.log`）

| 方向 | 用例 | 结果 |
|---|---|---|
| 解析→OCCT | 100×80×50 盒 | volume `rel_err 2.91e-16`，area `0` |
| 解析→OCCT | 带 r5 通孔盒 | volume `rel_err 6.04e-12`，area `rel_err 2.74e-5` |
| OCCT→解析 | 盒 / 孔 / 圆角 r6 / 倒角 4 / 内抽壳 2 / 外抽壳 2 / 锥台 r20→r5 | **全部 `volume=0, faces=0`**（parser 返回 `Ok` 的空实体） |
| OCCT→解析 | 封闭双壳抽壳（`BREP_WITH_VOIDS`） | `Err "No MANIFOLD_SOLID_BREP or FACETED_BREP found in STEP"` |
| cadrum `Mesh` | fillet r6 | `62 vertices / 62 normals / 144 indices (48 tris) / 48 face_ids / 60 edge-polyline pts` |

**字段映射结论**：`positions/normals/edge_polylines = Vec<f32>`（f64→f32 降精度）、`indices/triangle_face_ids = Vec<u32>`（`usize→u32`、`u64` 面地址必须**重映射**不能截断）、`dist_to_intersection` **cadrum 无对应，只能填占位值**。

**附带实测**：OCCT `bounding_box()` 带公差（外抽壳 `+2` 的 bbox 是 `[-2.000001, …]`）→ 任何"bbox 完全一致"的断言必须改成容差断言（≤1e-5）。

## 10. 对 plan / contract 的追加修改建议

### 10.1 契约（`T15.0b_contract.md`）必须改的

| 编号 | 现文 | 改成 | 依据 |
|---|---|---|---|
| D3 | 只说 `build()` | 增加：**`build_vec()` 为默认路径**，`len != 1` 时返回结构化错误；`NotOne(n)`/`NotOne(0)` 是正常返回；`union(a,a)` 会 `Err` | §9.1 |
| D6 | `sew` 代理 | 保持，但补一句"**无法拆壳**，因此多壳件（内腔）永远是假阴性；导出往返门是唯一真门禁" | §9.2 / survey §2.1 |
| D7 | "11 个谓词变体，实现 10 个" | **12 个变体，实现 11 个**（`FromFeature` 显式 Err）；并新增：选择器只能在**同一 solid 实例**上求值，`clean()` 会重编号；`Vec<u32>` 由 `u64` 地址**重映射**（1 基、遍历序），不得截断 | 契约数与 `lib.rs:87-118` 不符；`R3_ids.log` |
| D7 附注 | 无 | `Face` **没有法向 API**：`face_geometry.normal` 只能 `Face::project(Face::center()).1`；对曲面是**样本点法向**，`NormalParallel` 只对平面保证正确 | survey §2.9 / §3.2 |
| **D8 新增** | 无 | **`extrude_polygon(draft_deg != 0)` 在 OCCT 后端返回 `Err("draft not supported by the OCCT backend")`**，由 `AutoKernel` fallback 到解析后端并记录；禁止静默忽略拔模 | §9 #9 |
| **D9 新增** | 无 | **桥是单向的**：解析→OCCT 走 STEP（1e-12 量级）；**OCCT→解析不可行**。OCCT 体的网格/元数据必须由 `cadrum::Solid::mesh` + `Face/Edge` 遍历生成 | §9.3 |
| **D10 新增** | 无 | **句柄命名空间**：`AutoKernel` 是唯一句柄分配者（`HashMap<u64, BackendRef{Analytic(u64)|Occt(u64)}>`），或 OCCT 侧从 `1<<32` 起分配；必须有负向测试证明两后端 handle 不复用 | `PLAN_REVIEW_2.md` S3 |
| **D11 新增** | 无 | **导出接口**：`write_step`/`read_step` 必须进入 trait（默认 `Err`），否则"OCCT 是导出权威"无法兑现、T6 门禁无接口可调 | S4 |
| **D12 新增** | 无 | **`Error` 不可断言变体相等**（无 `PartialEq`/`Clone`），只能 `matches!` + `to_string().contains(..)`；变体名是 `Tesselation`（单 s） | survey §1.10 |
| **D13 新增** | 无 | **`shell` 的失败条件是"几何塌陷"，不是"封闭盒"**：封闭盒 `-0.5/-2` 会成功（体积 271/64384），只有 `-30`（超半壁厚）才 `Err`。T3 的测试名/注释必须改 | survey §0 坑一 |

### 10.2 计划（`phase15a-occt-kernel.md`）必须改的

| 编号 | 位置 | 改成 |
|---|---|---|
| M1 | T7/T8/T9 全部 | **删除"迁移到 `AutoKernel`"的写法**。三个装配构建器不经过 trait（`grep HybridGeometryKernel crates/aether-app/src/` = 0），真实迁移对象是 9 个自由函数构造入口 + 48 处 `BRepSolid` 引用。**建议把 82 件迁移整体移出 15A**（见 §10.3） |
| M2 | Goal 段 | "闭合三个致命缺陷"只对 **DSL/MCP 路径（世界 1）** 成立：chassis/turbofan **零** 圆角/抽壳调用，porsche 只有 1 个 fillet + 1 个 chamfer。必须改写目标陈述 |
| M3 | T1 Step 1 | 冷构建改成预置 `OCCT_ROOT` 配方，并写出目录来源与 473 MB 体积；CI 侧用 `CADRUM_PREBUILT_URL` 或缓存 |
| M4 | T1 Interfaces | 补 **17 个 trait 方法的覆盖矩阵**（`PLAN_REVIEW_2.md` §4）：明确 `export_snapshot`（必实现、需 mesh）、`extrude_polygon`、`revolve_profile`、`sweep_profile`、`loft_sections`、`mirror_solid`、`translate_solid` 的归属；**3 个默认实现是静默 `Ok(base_handle)`，OCCT 后端必须覆盖** |
| M5 | T2 | 布尔实现按 §9.1；`read_step` 必须拒绝空 `Vec`（cadrum 读不到实体返回 `Ok(vec![])`） |
| M6 | T3 | `fillet_is_a_true_arc` 数值对（618.0533 正确）；但 bbox 断言改容差；"封闭盒必 Err"改成"塌陷必 Err"；补 `SelfHealingWarningContract` 决策（OCCT 不自愈，返回 `Err`，自愈只能由 fallback 到解析后端提供） |
| M7 | T4 | 谓词数 12/11；`EdgeConvexity` 必须显式决策（Err 或"反查邻面 + contains 探针"，配方见 survey §3.3）；`TopologyDomain::Vertices` 无原生支持；`NormalParallel` 曲面返 `Err` |
| M8 | T5 | 桥方案只剩一种（B2 单向）；必须处理 handle 命名空间；`fallbacks()` 语义补上"因何 fallback"的枚举 |
| M9 | **新增 T5.5** | **内核接管**：写域 `crates/aether-mcp/src/tools.rs`、`crates/aether-app/src/{server,main,lib}.rs`；`McpWorkspaceState.kernel` 换 `AutoKernel`；`active_solid()`/导出走 trait；默认 feature 关闭（opt-in），并写清两种模式各自的测试归属 |
| M10 | **新增 T6.5** | **断言归属**：`capability_boundary_eval.rs`（17 处 `get_solid`、`exact_brep` 面数断言）**保持跑解析内核**并加注释；新增 OCCT 版能力评估；`shell_export_honesty.rs`/`catia_volume_regression.rs`/`spec_parameterization_eval.rs`/`fixtures` 的归属与改动权限写进任务（现稿 T11 写域 `docs/evidence/` 改不了它们） |
| M11 | T10 | 拆 T10a（crate 内 feature，波次 2）/ T10b（全链 feature 传播，依赖 T5）；补 `aether-app/lang/mcp` 的 `Cargo.toml` 写域；`grep -c` 期望 0 的假失败要写成 `test "$(… || true)" -eq 0`；删掉"CI 加 rust-cache"（`ci.yml:23` 已有） |
| M12 | T3/T4 顺序 | 消除"T3 临时取边逻辑"无人替换的漏洞：把替换登记为独立任务，或让 T4 先做 |
| M13 | 全文 | 任务/brief 计数改正（12 行总表 / 11 个任务 / 9 个 brief 小节）；T1 期望通过数改 4；T3 测试数改 6；`-j 1` 与 clippy `-j 2` 的例外写清；T11 的 `PY=` 路径加引号或用正斜杠；`git add docs/evidence/T1.log` 改为先创建或 `git add docs/evidence/` |

### 10.3 Lead 建议的范围收缩（需要用户确认）

**这十条实测合起来指向同一个结论：Phase 15A 应只做"世界 1"（DSL/MCP 内核路径），把 82 件装配迁移整体推到后续阶段。**

理由（全部有证据）：
1. 三个致命缺陷的复现脚本（`capability_boundary_eval.rs`）全部是**世界 1** 的白盒测试；82 件装配**不用** fillet/shell（chassis 0 次、turbofan 0 次、porsche 1+1 次）。
2. 世界 2 的迁移机制在计划里是错的（不经过 trait），且会撞上：不相交并集 `NotOne(n)`、`union(a,a)` 报错、`exact_brep_parts`/`has_exact_brep` 语义归零、6 个测试文件 + 2 个 fixture 必须改、弹簧/螺纹特征在 trait 上没有对应方法。
3. spec 自己允许部分迁移（`spec:183` "允许部分零件保留解析后端，但必须显式标注"），但 15A 现在的估时（T7–T9 = 11–13 天）没有把这 6 个测试与 2 个 fixture 的返工算进去。
