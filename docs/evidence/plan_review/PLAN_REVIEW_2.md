# Phase 15A 计划一致性复评（PLAN_REVIEW_2）

- **被审对象**：`docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md`（453 行，下称 plan，行号 `plan:NNN`）
- **前置决策**：`docs/evidence/T15.0b_contract.md`（108 行，D1–D7，下称 contract）
- **规格**：`docs/superpowers/specs/2026-12-03-phase15-industrial-kernel-design.md`（221 行，下称 spec）
- **上一轮评审**：`docs/evidence/plan_review/PLAN_REVIEW.md`（338 行，B1–B12）
- **审查方式**：纯静态。读源码、读 cadrum 0.9.2 源码、算术复核、精确签名核对。**未运行 cargo、未构建、未修改产品树。** 唯一写入文件为本文件。
- **HEAD**：`880c09f`（工作树干净）
- **cadrum 源码**：`C:\Users\zsfzr\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\cadrum-0.9.2\`
- **与同批 `LEAD_STRUCTURAL_FINDINGS.md` 的关系**：独立得出，结论在 F1/F3/F4/F5/F6 上收敛；本文件纠正了其中两处计数（见 §3 #8、§3 #9），并补充了它没有的 S2/S3/S4/S5/S6/S7 六条阻断项。

---

## 0. 结论

**不能按现稿执行。** 计划的"世界 1"（T1–T6：新 crate + trait 扩展 + AutoKernel + 门禁）方向正确、契约修正到位（B1–B12 中 9 条真修了），但**它没有回答"谁把 AutoKernel 装进产品"**：全仓唯一被 app/MCP 实际使用的内核是 `McpWorkspaceState.kernel: HybridGeometryKernel`（`crates/aether-mcp/src/tools.rs:47`），导出走 `StepPart21Writer::compile_brep_solid_to_stp_string(&BRepSolid)`（同文件 `:1487-1488`），而 chassis/turbofan/porsche 三个装配构建器**完全不经 `GeometryKernelTrait`**、直接调 `make_box_brep`/`boolean_brep_fast`/`revolve_profile_brep` 等自由函数（`crates/aether-app/src/chassis.rs:5-14`）。计划里没有任何任务的写域覆盖 `crates/aether-mcp/`，T9 只覆盖 `crates/aether-app/src/`，T7/T8 又假设"迁移 chassis 到 AutoKernel"——**按它执行，三个致命缺陷在交付物里一个都不会被修好，只会多出一个没人调用的 crate 和几条自测**。

最致命的一条是 **S1**：`AutoKernel` 是默认接管还是 opt-in，计划全篇零字交代（`grep -n "AutoKernel" plan` 只有 5 处，全在 T5/T7 的"做什么"里，没有一处说"哪里切换"）。这一句不写清，"既有 178 测试必须全绿"与"圆角从 2 段折面变成真圆弧"在数学上不可能同时成立——因为既有测试里至少 5 个文件把当前缺陷当预期行为钉死（§5）。

---

## 1. 阻断级发现

### S1（最致命）没有"接管点"任务：AutoKernel 不会进入任何产品路径

- **位置**：`plan:92`（T5 交付 `AutoKernel`）、`plan:94-95`（T7/T8 迁移 chassis 到 `AutoKernel`）、`plan:96`（T9 写域 `crates/aether-app/src/`）、`plan:439`（Self-Review 覆盖声明）
- **计划假设**：把 `AutoKernel` 写进 `aether-kernel`，再把 chassis 迁过去，产品就换成 OCCT 了。
- **实际**：
  1. **没有任何一处代码被指定为切换点**。`grep -n "AutoKernel" plan` 只有 `plan:9/92/189/338-352/412`，全是"造什么/怎么测"，没有一处说 `McpWorkspaceState`、`LiveAppBackend`、`main.rs` 里哪个字段/构造点改成 `AutoKernel`；也没有 `feature`/`env`/`opt-in` 字样（`grep -n "feature\|cfg\|opt-in" plan` 只命中 `plan:22/326/332`，是 cadrum 的 feature gate，与内核选择无关）。
  2. **唯一的活内核是具体类型**：`crates/aether-mcp/src/tools.rs:47` `pub kernel: HybridGeometryKernel`，`:62` `kernel: HybridGeometryKernel::new()`；`crates/aether-app/src/server.rs:11,17` 的 `LiveAppBackend` 持 `Arc<Mutex<AetherMcpServer>>`，因此 app 的 HTTP/MCP 全部走这个具体内核。
  3. **导出权威也是具体类型**：`crates/aether-mcp/src/tools.rs:1475-1488`（`aether_export_manufacturing_bundle`）取 `active_solid(state) -> Arc<StoredSolidState>`，再 `StepPart21Writer::compile_brep_solid_to_stp_string(&solid)`。`active_solid` 定义在 `:300-303`，是 `state.kernel.get_solid(handle).ok()` —— **`get_solid` 是 `HybridGeometryKernel` 的固有方法，不在 trait 上**。
  4. **chassis 完全不用 kernel**：`crates/aether-app/src/chassis.rs:5-14` 直接 `use aether_kernel::brep::{boolean_brep_fast, make_box_brep, make_cylinder_brep, BRepSolid}`、`exact_boolean::extrude_polygon_exact`、`exact_features::{revolve_profile_brep, solid_from_exact_brep, translate_brep_solid}`、`mechanical_features::{helix_spring_closed_ground_brep, hex_bolt_threaded_brep, sweep_ybc_tube_brep}`、`step_io::StepPart21Writer`。`grep -rn HybridGeometryKernel crates/aether-app/src/` → **0 命中**。`build_and_export_chassis_with_spec(out_dir, spec)`（`:1489`）**连 kernel 参数都没有**。
  5. **写域不覆盖**：T5 写域 `crates/aether-kernel/`；T9 写域 `crates/aether-app/src/`（非 chassis.rs）。`crates/aether-mcp/` **不在任何任务的写域**，而它是产品内核的持有者与导出者。
- **证据**：上述文件行号；`plan:121` 的"写域互斥"表。
- **修法（二选一，必须写进 plan 正文）**：
  - **A（真修）**：新增 **T5.5「内核接管」**，写域 `crates/aether-mcp/src/tools.rs`、`crates/aether-app/src/{server,main,lib}.rs`，交付四件事：(a) `McpWorkspaceState.kernel` 改成 `AutoKernel`（或 `Box<dyn GeometryKernelTrait + ExportAuthority>`）；(b) `active_solid()` 改成"解析体走 `get_solid`、OCCT 体走新通道"的双通道；(c) 导出改成 `AutoKernel` 的 `write_step`；(d) 明确 `AutoKernel` 是默认（在所有构造点替换）还是 `--features occt` 选中，并把两种模式各自的测试归属写清。
  - **B（缩范围）**：删掉 T7/T8/T9，把 Goal 从"闭合三个致命缺陷"改成"交付 OCCT 后端 crate + 导出往返门，产品路径不动"，并在 `plan:7` 写明"本阶段不改变 82 件装配的既有输出"。
  - **不允许**：保留现稿的"迁移 chassis"说法而不写接管点——那是把不可执行的活留给子代理。

### S2 `GeometryKernelTrait` 17 个方法只覆盖 9 个；其中 `export_snapshot` 是无默认值的必实现方法，且 app 每个 pipeline 步都调它

- **位置**：`plan:87-97` 任务表；`plan:443` 自称"类型一致性…在首次出现的任务定义"
- **计划假设**：T1 建骨架 + T2/T3/T4 补实现，trait 就齐了。
- **实际**：trait 共 **14** 个方法（`crates/aether-contracts/src/lib.rs:237-330`），其中 **8 个无默认实现**（`create_box`/`create_cylinder`/`extrude_polygon`/`boolean_op`/`apply_fillet`/`apply_shell`/`query_selector`/`export_snapshot`），6 个有默认（`apply_chamfer`→`Ok(base)`、`mirror_solid`→`Ok(base)`、`translate_solid`→`Ok(base)`、`revolve_profile`/`sweep_profile`/`loft_sections`→`Err`）。再加 plan 新增 3 个（`solid_volume`/`is_watertight`/`inertia`）= **17**。计划实际交代的：`create_box`(T1)、`create_cylinder`(T1)、`boolean_op`(T2)、`apply_fillet`(T3)、`apply_chamfer`(T3"同理")、`apply_shell`(T3)、`query_selector`(T4)、`solid_volume`(T1)、`is_watertight`(T2)、`inertia`(T3) = **10 个**（`apply_chamfer` 一句带过）。**完全没有任务的 7 个**：`extrude_polygon`、`revolve_profile`、`sweep_profile`、`loft_sections`、`mirror_solid`、`translate_solid`、`export_snapshot`。
  - `export_snapshot` **没有默认实现**（`lib.rs:322-329` 无 body），所以 `AutoKernel` 必须自己实现；而它返回的 `ConstructiveStepSnapshot`（`lib.rs:200-219`）要求 `main_solid_mesh: TessellatedSolidContract`、`faces: Vec<FaceMetadataContract>`、`edges: Vec<EdgeMetadataContract>`。解析后端靠 `tessellate_brep_solid(&BRepSolid)`+`to_face_metadata`/`to_edge_metadata` 填（`crates/aether-kernel/src/tessellator.rs:358-361`）；**OCCT `Solid` 没有 `BRepSolid`**，只有 `Solid::mesh(iter, Tessellation) -> Result<Mesh, Error>`（cadrum `src/lib.rs:257`），返回 `Mesh { vertices: Vec<DVec3>, normals: Vec<DVec3>, indices: Vec<usize>, face_ids: Vec<u64>, edges: Vec<DVec3> }`（`common/mesh.rs:9-30`）——类型全不同（f64→f32、usize→u32、u64→u32、NaN 分隔 polyline→`Vec<f32>`），且 `EdgeMetadataContract` 要的 `dihedral_angle_deg`/`convexity`/`provenance_feature` **cadrum 一个都没有**。
  - `export_snapshot` 是真实调用点：`crates/aether-lang/src/evaluator.rs:90` 每个 pipeline 步一次，它喂 `ConstructiveStepSnapshot` 给 UI 时间线、MCP 响应、decompiler。
- **证据**：`lib.rs:237-330,200-219`；cadrum `src/lib.rs:257`、`common/mesh.rs:9-30`；`plan` 全文 grep `export_snapshot` = **0 命中**，grep `mesh` 也只有 `plan:104`（TB2 的 HLR 无关项）。
- **修法**：在 T1 Interfaces 段补一张 17 行的方法矩阵（负责人 / 数据来源 / 失败时 fallback 还是 Err），至少：新增 `T1.5` 明确 `export_snapshot` 的 OCCT 填法（`Solid::mesh` + 面/边遍历 + 显式声明 `provenance_feature=""`、`convexity` 用 dihedral 角符号推导、`dihedral_angle_deg` 无 API 时置 NaN 并在 `healing_warning`/文档标注），并在 `aether-contracts` 加"OCCT 体无 provenance"的字段级注释。否则 `AutoKernel` 编不过（`export_snapshot` 无默认）。

### S3 `AutoKernel` 的两个后端都从 handle=1 开始分配，没有命名空间映射 → 会静默取错实体

- **位置**：`plan:142`（`next_id: AtomicU64`）、`plan:344`（`AutoKernel` 同时持有 `HybridGeometryKernel` 与 `OcctKernel`）
- **计划假设**：两个内核的 `u64` 句柄可以直接混用。
- **实际**：`HybridGeometryKernel::new()` 的 `next_handle` 从 **1** 开始（`crates/aether-kernel/src/tessellator.rs:39-42`，`alloc_solid` 在 `:45-52`）；`OcctKernel` 按 `plan:142` 的 `AtomicU64` 也从 **1** 开始。`GeometryKernelTrait` 的方法签名只带裸 `u64`（`lib.rs:238,256,263,314,321`），**没有任何 tag 区分后端**。`AutoKernel::new()` → `create_box` 在解析侧拿 handle=1；`apply_fillet` 解析失败 fallback 到 OCCT，OCCT 分配新 handle=1；随后上层 `solid_volume(1)` 在解析表里命中"抽壳前的盒子"→ **返回错体积且不报错**。这正是本项目一直在打的那类静默错误（契约 D4 的静默 no-op 同族）。
- **证据**：上述行号；contract D2/D7 只谈 id 在单实例内有效，没有谈 handle 命名空间。
- **修法**：`AutoKernel` 自己成为唯一句柄分配者，内部维护 `HashMap<u64, BackendRef>`（`enum BackendRef { Analytic(u64), Occt(u64) }`），对 trait 永远返回自己的 id；或在 T1 就把 `OcctKernel` 的 `next_id` 初始化为 `1<<32`，并在 `AutoKernel` 文档写死。两者都要有一条 **负向测试**："同一 `AutoKernel` 上解析体与 OCCT 体的 handle 不复用"。

### S4 trait 上没有 STEP 导出方法 → "OCCT `Solid` 是导出唯一权威"无法通过 `AutoKernel` 兑现，T6 的门禁也没有接口可调

- **位置**：`plan:9`（"OCCT `Solid` 是构建与导出的唯一权威"）、`plan:212`（T2 在 `OcctKernel` 上写 `write_step(&self,h)->Result<Vec<u8>,String>`）、`plan:391-401`（T6 测试写 `build → volume → write_step → read_step → volume`）
- **计划假设**：T2 给 `OcctKernel` 加固有方法就能被高层使用。
- **实际**：`GeometryKernelTrait`（`lib.rs:237-330`）**没有任何读写 STEP 的方法**，plan 的新增方法清单（`plan:145-148`）也没有。T6 的 `every_feature_combination_roundtrips_within_1e_6` 在 `crates/aether-app/tests/` 里跑，它能拿到的类型只能是 `AutoKernel`——`AutoKernel` 上没有 `write_step`/`read_step`（`plan:343-345` 的接口只有 `FallbackRecord`/`fallbacks()`）。产品侧的导出路径 `crates/aether-mcp/src/tools.rs:1487-1488` 与 `crates/aether-app/src/chassis.rs`（3 处 `StepPart21Writer`）都是 `BRepSolid` 直写，**改不到 OCCT `Solid`**。
- **证据**：`lib.rs:237-330`；`plan:212`；`plan:391-401`；`tools.rs:1475-1488`。
- **修法**：把导出做成 trait 的一部分（二选一）：
  - 给 `GeometryKernelTrait` 加 `fn write_step(&self, h: u64) -> Result<Vec<u8>, String>` 与 `fn read_step(&self, b: &[u8]) -> Result<u64, String>`（默认 `Err`，`HybridGeometryKernel` 用 `StepPart21Writer`/`StepPart21Parser` 实现，`OcctKernel` 用 `Solid::write_step`/`read_step`），并写进 T1 的新增方法清单；
  - 或定义独立 `trait ExportAuthority`，T5 的 `AutoKernel` 同时实现它，T6 显式依赖该 trait。
  现在这样，T6 的第一个测试**编译不过**。

### S5 `Face::id()/Edge::id()` 是 `u64`，trait 与全部元数据契约是 `u32`；plan 里没有任何映射规则

- **位置**：`plan:149`（`edge_ids -> Vec<u64>`）、`plan:90`（T4）、`plan:314`（T4 brief）
- **计划假设**：id 类型差异可以忽略。
- **实际**：cadrum `EdgeStruct::id(&self) -> u64`（`traits.rs:315`）、`FaceStruct::id(&self) -> u64`（`traits.rs:465`），且 `impl Clone for Solid` 是 **deep_copy 重建拓扑**（`occt/solid.rs:523-527` 注释明说 post id 失效）；而契约层是 `query_selector(&self, ...) -> Result<Vec<u32>, String>`（`lib.rs:321`）、`FaceMetadataContract.face_id: u32`（`lib.rs:132`）、`EdgeMetadataContract.edge_id: u32`（`:146`）、`adjacent_face_ids: Vec<u32>`（`:152`）、`TessellatedSolidContract.triangle_face_ids: Vec<u32>`（`:161`）、`SelfHealingWarningContract.offending_edge_ids: Vec<u32>`（`:195`）、`SpatialAnchorContract.picked_face_ids/picked_edge_ids: Vec<u32>`（`:225-226`）。解析后端的 `evaluate_selector` 直接返回 `BRepSolid.faces[].face_id`（`crates/aether-kernel/src/selector.rs:10-24`），本来就是 u32。
- **后果**：T1 定义 `Vec<u64>`、T4 要产出 `Vec<u32>`，中间没有任何规则（截断？重新编号？0 基还是 1 基？跨查询稳定吗？）。两个子代理会各自拍一个答案，`query_selector` 的结果拿去喂 `picked_face_ids` 时对不上，且 `export_snapshot` 的 `face_id` 与 `query_selector` 的返回值必须同一套编号——plan 没有一条约束。
- **证据**：上述行号。
- **修法**：在 T1 的 Interfaces 段写死一条：`OcctKernel` 每次调用重建 `u64 -> u32` 密集索引映射，**1 基、按 `Solid::iter_face()/iter_edge()` 的稳定遍历序**，且明确"该 u32 只在当前 handle 的当前版本内有效，clone/boolean/fillet 后必须重新查询"；T4 的测试必须断言"同一 handle 调两次 `query_selector` 返回同一组 u32"，`export_snapshot` 的 `faces[].face_id` 用同一映射。

### S6 T10 的验收命令不可能通过，且 T10 排在它依赖的 Cargo 变更之前

- **位置**：`plan:91`（T10 依赖 T1、波次 2）、`plan:326-330`（Step 1）、`plan:332`（Step 2）
- **计划假设**：`cadrum` 设成 optional + `default = ["occt"]` 之后，`cargo build --no-default-features -p aether-app` 就不拉 cadrum。
- **实际**：
  1. `crates/aether-app/Cargo.toml:13` 是 `aether-kernel = { path = "../aether-kernel" }`，**没有 `default-features = false`**；`crates/aether-app/Cargo.toml` 里**没有 `[features]` 段**。`cargo build -p aether-app --no-default-features` 只会关掉 **aether-app 自己**的 default features（它没有），**不会**关掉依赖边上的 default features。特性统一（feature unification）会把 `aether-kernel` 的 `occt` 打开 → cadrum 照样被编译 → `grep -c cadrum` 不可能是 0。要让这条命令成立，必须在 `aether-app`、`aether-lang`、`aether-mcp`、`aether-kernel` 四级都加 `optional`/`default-features = false` + feature 传播，而 T10 的写域只有"根 `Cargo.toml`、`crates/aether-kernel*/Cargo.toml`、`.github/workflows/ci.yml`"（`plan:91`）——**`crates/aether-app/Cargo.toml`、`crates/aether-lang/Cargo.toml`、`crates/aether-mcp/Cargo.toml` 不在写域内**。
  2. **顺序死锁**：`occt` 特性若要真正切断 cadrum，`dep:` 语法必须指向一个**已存在的 optional 依赖**。`aether-kernel → aether-kernel-occt` 这条依赖由 **T5**（波次 3）加入（`plan:340` 的 Files 含 `crates/aether-kernel/Cargo.toml`）。T10 在**波次 2**。T10 若自己加，就和 T5 改同一个文件同一位置；T10 若不加，`occt = ["dep:aether-kernel-occt"]` 直接 cargo 报错"`aether-kernel-occt` is not an optional dependency"。
  3. `grep -c` 在计数为 **0** 时退出码是 **1**。`plan:329` 是独立一行，本身不会中断；但 `plan:326` 要求"在 `tests/feature_gate.rs` 里断言 `cfg!(feature="occt")` 与依赖条件编译一致"，一旦执行者写成 `cmd && test $(...) -eq 0` 或 `set -e` 脚本，这条"期望 0"会**假失败**。正确写法：`test "$(cargo tree -p aether-app --no-default-features | grep -c cadrum || true)" -eq 0`。
  4. 附带事实错误：`plan:332` 说"CI 加 `Swatinem/rust-cache`（缓存 `~/.cargo` 与 `target`）"—— `.github/workflows/ci.yml:23` **已经**有 `- uses: Swatinem/rust-cache@v2`。要加的是 `timeout-minutes` 与 cadrum 版本 pin 校验，不是 cache。
- **修法**：T10 拆成 **T10a（crate 侧 feature：`aether-kernel-occt` 的 `cadrum` optional + `default=["occt"]` + `#[cfg]` 空壳，波次 2）** 与 **T10b（全链条 feature 传播 + 纯解析构建 + CI，依赖 T5，波次 4 之前）**；T10b 写域补 `crates/aether-app/Cargo.toml`、`crates/aether-lang/Cargo.toml`、`crates/aether-mcp/Cargo.toml`；验收命令改成 `cargo tree -p aether-kernel-occt --no-default-features | grep -c cadrum` 再加一条全链条的（用 `--features` 显式关闭）；并在 plan 里删掉"CI 加 rust-cache"。

### S7 波次 2 的"写域互斥"不成立，且四个任务的测试文件不在总表写域里

- **位置**：`plan:121`（"四者只依赖 T1 且写域是不同文件…**这是本计划唯一的真实并行点**"）
- **计划假设**：T2→boolean/io、T3→features、T4→selector、T10→Cargo/CI 四组文件互不相交。
- **实际**：
  1. **T10 ↔ T1**：feature gate 的必然后果是 crate 在 `occt` 关闭时不能引用 cadrum。`plan:332` 说"`aether-kernel-occt` 的 target 在 `occt` 关闭时不编译（或用 `#[cfg]` 空壳）"——这必须改 `crates/aether-kernel-occt/src/lib.rs`（把 `mod boolean/io/features/selector` 挂 `#[cfg(feature="occt")]`），而 `lib.rs` 是 **T1 的写域**（`plan:87`），不在 T10 声明里。
  2. **T10 ↔ T2/T3/T4**：若选择"`#[cfg]` 空壳"而不是"整 crate 不编译"，则 `boolean.rs`/`io.rs`/`features.rs`/`selector.rs` 内部每个 `use cadrum::…` 都要 `#[cfg]`——那是 T2/T3/T4 的写域。两种实现路线都会越界。
  3. **T2/T3/T4 的测试文件不在总表写域**：总表 T2/T3/T4 写域只写了 `src/{boolean,io}.rs`、`src/features.rs`、`src/selector.rs`（`plan:88-90`），而各自 brief 明确要**新建** `tests/{boolean_step,watertight}.rs`、`tests/fatal_defects.rs`、`tests/selector.rs`（`plan:210,258,312`）。按"写域互斥"的字面规则，这些新文件没有 owner。虽然实际不冲突，但总表的写域声明与 brief 矛盾，Lead 按总表判"越界"会误杀。
  4. **T3 的测试标签 `fatal_defects.rs` 与 T2 的 `watertight.rs` 都可能需要同一个"建 100×100×50 板 / 平移立方体"辅助**——若两边互相 `use` 对方 tests 文件（Cargo integration test 不能跨文件 use），会各自复制一份，不是冲突但会漂移。
- **证据**：`plan:87-91`、`plan:121`、`plan:210/258/312/326`。
- **修法**：总表写域一律补上 `crates/aether-kernel-occt/tests/<brief 声明的文件名>`；把 feature gate 的 `#[cfg]` 归属写进 T1（T1 就产出 `#[cfg(feature="occt")]` 骨架，T10 只改 Cargo/CI），这样 T10 的写域真的只剩 Cargo/CI；或者干脆把 T10 从波次 2 移到波次 3 之后（见 S6 的顺序死锁）。

### S8 T3∥T4 的"临时取边逻辑"没有任何任务负责替换 → 会永久留在 `features.rs`

- **位置**：`plan:301`（"本任务阶段先用 `topology::edge_ids` + 一个临时'取最长的顶面边'逻辑，T4 合并后换成真 selector；在 `T3.log` 里写明这个临时代码的位置与替换计划"）、`plan:318`（"供 T3 把临时逻辑替换掉"）
- **计划假设**：T4 合并后有人会回去改 T3 的代码。
- **实际**：波次 2 结束后 T3 与 T4 都已合并，**没有任何任务再打开 `crates/aether-kernel-occt/src/features.rs`**。T5/T6 只碰 `aether-kernel` 与 `aether-app/tests`；T7+ 不碰 OCCT crate。`plan:318` 的"供 T3 替换"是一句愿望，没有任务 id、没有依赖边、没有门禁能发现它没被替换（T3 的测试自己造 selector，临时逻辑照样通过）。
- **后果**：`apply_fillet`/`apply_shell` 在真实调用中**永远忽略传进来的 `SemanticSelectorContract`**，对任何选择器都"取最长的顶面边"。这是"上层继续假装支持未实现的特征"，正撞 spec:153 的反目标。
- **修法**：把替换动作登记成独立任务 **T4.5**（依赖 T3、T4，写域 `crates/aether-kernel-occt/src/features.rs`），出口判据 = "`grep -n '临时\|FIXME' features.rs` 为空 + `apply_fillet` 对两个不同 selector 返回不同边数"。

### S9 chassis/turbofan/porsche 的迁移在机制与能力上都不成立（不只是估算问题）

- **位置**：`plan:94-96`、`plan:410-416`
- **计划假设**：把 33 件"迁移到 `AutoKernel`"，3 件 2–3 天、其余 30 件 4–6 天。
- **实际**：
  1. **机制**：三个装配构建器不用 trait（S1 已证明）。要"迁移"，等于把 `chassis.rs` 的 60 处 `k_bool`、39 处 `make_box_at`、31 处 `make_cylinder_brep`、7 处 `extrude_polygon_exact`、11 处 `revolve_profile_brep`、3 处 `sweep_ybc_tube_brep`、3 处 `helix_spring_closed_ground_brep`、2 处 `hex_bolt_threaded_brep`、4 处 `solid_from_exact_brep` 全部改写成 `&dyn GeometryKernelTrait` 调用，并把返回的 `u64` 句柄再变回报告需要的 `volume_mm3/bbox/vertex_count/face_count/is_watertight/has_exact_brep/step_bytes`（`crates/aether-app/src/chassis.rs:23-40` 的 `ChassisPartRecord`）。
  2. **能力**：`helix_spring_closed_ground_brep`（3 处）和 `hex_bolt_threaded_brep`（2 处）**在 `GeometryKernelTrait` 上没有任何对应方法**，cadrum 也没有弹簧/螺纹 API（只有 `Edge::helix` + `Solid::sweep`/`loft`，cadrum `traits.rs:377,676,699`）——需要**新的特征工作**，不是"迁移"。
  3. **报告字段**：`ChassisBuildReport` 现字段是 `all_watertight`、`exact_brep_parts`、`total_volume_mm3`…（`chassis.rs:480-509`），T7 要加 `fallback_count`/`occt_parts`（`plan:412`）——但 `exact_brep_parts` 的语义（"多少件带解析 exact_brep"）在 OCCT 后端恒为 0，`spec_baseline_volumes.json` 里 chassis 记的是 `31`、turbofan `23`、porsche `null`，`spec_parameterization_eval.rs:146-154` 会直接判"漂移"。T7/T8 的 brief 只说"记录迁移前后体积"，**没有一个字**处理 `exact_brep_parts` 与 `has_exact_brep` 这两个会变红的字段。
- **证据**：`chassis.rs:23-40,480-509`；cadrum `traits.rs:377,676,699`；`spec_baseline_volumes.json` 的 `exact_brep_parts`；`spec_parameterization_eval.rs:146-154,208-217`。
- **修法**：T7 的第一条不是"迁移 3 件"，而是"**先定义迁移后 `ChassisPartRecord`/`ChassisBuildReport` 各字段的来源与语义**（`exact_brep_parts` 改名为 `occt_parts`？`has_exact_brep` 改 `has_analytic_brep`？报告 JSON 是外部契约，改名要同步 4 个测试与 2 个 fixture）"，并在 T8 之前补一个"弹簧/螺纹/YBC 管在 OCCT 后端的实现或显式排除"的决策（若排除，就与 spec:183"允许部分零件保留解析后端，但必须显式标注"对齐，并把这个标注字段写进报告）。

### S10 "既有 178 测试必须全绿"与"三个致命缺陷闭合"在既有测试上互相排斥；且改这些测试的文件没有任务

- **位置**：`plan:23`（"不得放宽任何既有断言或容差"）、`plan:27`（"基线 178 通过"）、`plan:439`（覆盖声明）
- **计划假设**：新 crate 加进来，旧测试不受影响。
- **实际**（详见 §5）：既有测试里有 5 个文件把"当前几何/当前表示"钉死，任何真实切换都会让它们变红；而计划**没有给任何一个任务**授权修改它们，T11 的写域只有 `docs/evidence/`，连 `catia_volume_regression.rs` 的 `EXPECTED_EXACT_PARTS=75` 都改不了。
  - 关键矛盾的具体形态：`crates/aether-app/tests/capability_boundary_eval.rs` 直接 `HybridGeometryKernel::new()`（`:45`）并有 17 处 `get_solid`——它测的是**解析后端的当前行为**（`blind_faces == 8`、`obl_exact_faces == 7`、`exact_cnt == 6+N`、`warn_opt.is_some()` 的自愈回退）。只要这些测试保持用解析内核，它们**会继续绿**，但那样就证明"产品没换后端"；一旦把 app 默认内核换成 `AutoKernel`（S1 的 A 方案），这 17 处 `get_solid` 全部编译失败、上述断言全部失效。
- **证据**：§5 表；`crates/aether-app/tests/` 现状。
- **修法**：在 plan 里加一节 **"断言归属表"**，逐文件写：`capability_boundary_eval.rs` 保持解析内核（加注释"测 fast path 边界，不测产品内核"）；`chassis_boundary_eval.rs`/`spec_parameterization_eval.rs`/`catia_volume_regression.rs` 改成"跑两套后端各自一份 fixture"或"改为仅对 OCCT 输出断言 + 重新采基线"；`shell_export_honesty.rs` 改成"P0-1 门禁改为导出往返体积门（D6）"。并把修改权限写进任务：**新增 T6.5（写域 `crates/aether-app/tests/` 全部 + 两个 fixture）**，否则"178 全绿"是空话。

### S11 契约 D7 的谓词数自相矛盾（10 vs 11 vs 实际 12 变体），且 `Face` 没有 normal API，T1 的 `face_geometry{normal}` 无法按签名实现

- **位置**：`contract:94`（"OCCT 后端实现 **10 个谓词**"，随后列了 **11** 个名字）、`plan:90`（"10 谓词"）、`plan:314`（"11 谓词"）、`plan:149`（`face_geometry -> {center, normal, area, surface_kind}`）
- **实际**：
  - `SemanticPredicateContract` 有 **12** 个变体（`lib.rs:87-118`）：`NormalParallel/AxisExtreme/WithinSphere/SurfaceKind/EdgeConvexity/EdgeParallel/FromFeature/AdjacentToFaces/AreaRange/And/Or/Not`。去掉 `FromFeature`（显式 Err）应实现 **11** 个。contract 写"10"、plan 表写"10"、plan brief 写"11"，三个数互斥；T4 的"每个谓词至少一个正例、一个反例"到底覆盖 10 还是 11 个谓词，执行者会各拍一个。
  - **`Face` 没有法向访问器**。cadrum `FaceStruct` 只有 `id/area/surface/center/project/iter_edge`（`traits.rs:440-505`），没有 `normal()`。`Surface { origin, axis_z, axis_x, kind }` 的文档明确写 *"the face's own orientation is not folded in, so `axis_z` is not necessarily the outward normal of a planar face. `Face::project` reports that."*（`common/surface.rs:6-8`）。所以 `plan:149` 的 `face_geometry(...) -> {center, normal, area, surface_kind}` 只有 `project(center()).1` 一条路：对**曲面**（cyl/sphere/torus）`face.center()` 可能落在面外或面内任意点（`traits.rs:474-477` 明说"curved or concave faces place it off the face"），取到的 normal 只是该命中点的法向，不是"面法向"。`NormalParallel` 谓词与 `EdgeConvexity`（需要两面夹角符号）都依赖这个，plan 未提任何限制。
- **证据**：`lib.rs:87-118`；cadrum `traits.rs:440-505`、`common/surface.rs:6-8`。
- **修法**：contract D7 与 plan 统一改成"**12 个变体；OCCT 实现 11 个，`FromFeature` 显式 Err**"，T4 的测试数写"11 谓词 × 2 例 + FromFeature 1 例"；T1 的 `face_geometry` 改成 `{center, normal_hint, area, surface_kind}` 并在文档写死"normal 由 `Face::project(Face::center())` 得到，对曲面是样本点法向；`NormalParallel` 只对 `SurfaceKind::Plane` 保证正确，其余返回 `Err("NormalParallel on curved faces is not supported by the OCCT backend")`"，并把这条限制加进 T4 的 `T4.log`。

---

## 2. 需澄清但不阻断

- **N1 任务/ brief 计数错误**：`plan:447` 自称"含 13 个任务 brief"。实际：`^## T…brief` 小节 **9 个**（T1/T2/T3/T4/T10/T5/T6/「T7/T8/T9 合并」/T11），覆盖 **11 个**任务；总表 12 行（T0 无 brief，已完成，合理）；另有 TB1/TB2 两行**只有表项、没有 brief、没有依赖/波次**。三个数（12 行 / 11 任务 / 9 brief / 13 声明）互不相等，改成"本计划含 11 个任务 brief（T7–T9 合并成一节），TB1/TB2 属平行计划、本文件不给 brief"。
- **N2 T1 "期望 2 passed" 与它自己的测试清单不符**：`plan:192` 期望 `cargo test -p aether-kernel-occt` 有 2 passed，但 `plan:138` 声明了 `tests/{primitives.rs,send_sync.rs}`，`plan:160-180` 的 `send_sync.rs` 自己就有 **2 个** `#[test]`，`primitives.rs` 至少 box/cylinder 2 个 → **≥4**。改成"期望 4 passed（send_sync 2 + primitives ≥2）"，并给 primitives 的确切用例数。
- **N3 T3 "5 个测试"但列了 6 个**：`plan:260` 说"写 5 个测试"，`plan:262-296` 列了 6 个 `#[test]`（`fillet_is_a_true_arc`/`fillet_r49_succeeds_and_r60_errors`/`shell_is_inward…`/`shell_on_a_closed_box…`/`shell_that_changes_nothing…`/`inertia_is_about_world_origin…`），且 `plan:306` 没写期望通过数。改成 6。
- **N4 `-j` 参数自相矛盾**：Global Constraints `plan:20` 说"**所有** cargo 命令 `-j 1`"，但 `plan:198`/`plan:27`/`plan:422` 的 clippy 都是 `-j 2`。要么把约束写成"build/test 用 `-j 1`，clippy 用 `-j 2`（理由：…）"，要么统一。
- **N5 T11 的 bash 路径会被打断**：`plan:426` `PY=G:\tools\catia-v5-mcp-server\.venv\Scripts\python.exe` 在 bash 里反斜杠是转义符，赋值结果是 `G:toolscatia-v5-mcp-server.venvScriptspython.exe`，后面 `$PY` 直接 command not found。改成 `PY='G:\tools\catia-v5-mcp-server\.venv\Scripts\python.exe'` 或正斜杠 `PY=G:/tools/...`。（`plan:21` 的 `export TMP='G:\newcad\target\tmp'` 加了引号，写法不一致。）
- **N6 T11 的写域不够**：`plan:97` 写域 `docs/evidence/`，但 `plan:433` 要求"更新 `AETHER_CAD_PHASE9_14_REPORT.md`"——该文件在**仓库根**（`AETHER_CAD_PHASE9_14_REPORT.md`，20919 B），不在写域内。要么扩写域到根报告，要么改成"写 `docs/evidence/T11.log` 并在报告里加一节由 Lead 手工合并"。
- **N7 T9 把 48 处 `BRepSolid` 全部归给 `pose_export.rs`**：`plan:416` 写"`pose_export.rs`（48 处 `BRepSolid` 消费点中的其余部分）"。实测 48 = chassis 18 + porsche911 11 + turbofan 16 + **pose_export 3**（`grep -rn BRepSolid crates/aether-app/src/ | awk -F: '{print $1}' | sort | uniq -c`）。`pose_export.rs` 只有 3 处。这句会让执行者以为 `pose_export.rs` 有 45 处要改，或者反过来以为其余 45 处在 chassis 里（其实 chassis 归 T7/T8）。改成"48 = chassis 18 / turbofan 16 / porsche911 11 / pose_export 3；T9 只负责 pose_export 的 3 处 + mate/jounce/BOM/CATIA"。
- **N8 T9 的写域覆盖了 Self-Review 声明"不覆盖"的文件**：T9 写域 `crates/aether-app/src/`（非 chassis.rs，`plan:96`）**包含** `turbofan_engine.rs`(16 处 BRepSolid)/`porsche911.rs`(11 处)/`main.rs`/`server.rs`，而 `plan:439` 明确"未覆盖：turbofan/porsche 总装迁移"。同一份计划一边声明不覆盖、一边把它们划进写域。修法：把 T9 写域收窄成 `crates/aether-app/src/{pose_export.rs,main.rs,server.rs}`，并在 Self-Review 里改述"turbofan/porsche 保持解析后端，不迁移、不触碰"。
- **N9 T7 被要求改 `main.rs`，但 T7 写域只有 `chassis.rs`**：`plan:412` "…并在字段注释与 `main.rs` 输出里写明"，`plan:94` 写域 `crates/aether-app/src/chassis.rs`（分区 A）。`main.rs` 归 T9（波次 7）。这是 T7 的 brief 与写域直接冲突，要么把 `main.rs` 相关句子挪到 T9，要么 T7 写域加 `main.rs`。
- **N10 表达式里 `k_bool` 的计数**：`plan:453` 写"34 union / 27 subtract"。实测（`grep -o 'k_bool(' chassis.rs | wc -l` = **61**，含 1 处函数定义 → **60 个调用点**；`ConstructiveOpKind::BooleanUnion` **34**、`BooleanSubtract` **27**，其中 1 处是 `if op == ConstructiveOpKind::BooleanSubtract` 守卫（`chassis.rs:574`），不是调用）→ 实际是 **34 union / 26 subtract / 共 60 次**。改成 "60 次 `k_bool`（34 union、26 subtract）"。
- **N11 `git worktree` 的 target 目录没有约定**：`plan:43` 为每个任务建 `.worktrees/<task-id>`，`plan:152-158` 的冷构建用 `CARGO_TARGET_DIR=G:/newcad/target/t1-cold`（主树外），但 `plan:196-199` 的 Step 6 门禁**不设** `CARGO_TARGET_DIR` → 会在 `<worktree>/target` 里**再冷构建一次 OCCT（18 分钟）**。而 Global Constraint 说 commit 余量只有 ~1.8 GB、spec:83 说磁盘 2–3 GB。要么给所有命令统一 `CARGO_TARGET_DIR=G:/newcad/target`（worktree 之间共享，Cargo 会正确处理多 workspace 同 target），要么写明"每个任务的第一次 cargo 命令都要显式设 target dir"。
- **N12 `git add … docs/evidence/T1.log`**：`plan:200` 的 `git add` 列表含 `docs/evidence/T1.log`；若执行者尚未落盘该 log，`git add` 会以 "pathspec did not match any files" 失败，且 `plan:47` 规定"绝不 `git add -A`"。改成"先确保 `T1.log` 已创建，或用 `git add docs/evidence/`"。
- **N13 T6 的负向对照实现方式未定义**：`plan:398-401` "把抽壳件的 STEP 换成抽壳前父体的 STEP，断言门禁会发现（相对差 > 1e-6）"——但 `AutoKernel` 上没有"用给定 STEP 字节冒充某个 handle"的接口（S4），这条测试无法构造。需在 S4 的修法里顺带定义测试钩子（例如 `OcctKernel::replace_step_bytes_for_test`）。

---

## 3. 数值复核表

口径：`plan` 写的 / 我独立算的 / 结论。所有算术用精确有理数或高精度手算，未抄 plan。

| # | 项目 | plan 写的 | 我算的 | 一致？ |
|---|---|---|---|---|
| 1 | 圆角切除 `L(r²−πr²/4)`，L=80, r=6 | `618.0533...`（`plan:265`） | `80×(36−9π) = 80×7.72566611769… = 618.0532894154…` | ✅ |
| 2 | 开顶抽壳体积 100×80×50、壁厚 2 | `49792.0`（`plan:278`，另 contract:60） | `400000 − 96×76×48 = 400000 − 350208 = 49792` | ✅ |
| 3 | 外切圆柱后体积（基体 100×80×50，r=10，轴心 x=110，z 覆盖 −5..55） | `400000`（`plan:246`） | 圆柱与面 x=100 **相切于一条线**，交集体积 0 → 减掉 0 → 400000。轴心 x=100 时才嵌 10 mm、切掉半个圆柱 7853.98（plan 已改对） | ✅ |
| 4 | 平移盒的 `Iyy`（100×80×50，+1000 沿 x，单位密度） | 未给数值（`plan:293-295` 只说要测平移盒）；contract:69 给 `4.4166666666e11` | `∫(x'²+z²)dV = (4e11+4e10) + (100³/3·80·50 + 50³/3·100·80) = 4.41666666667e11` | ✅ |
| 5 | 两 10 mm 立方体、b 沿 +x 平移 7 mm 的 subtract | `700.0`（`plan:223`） | `1000 − 300 = 700` | ✅ |
| 6 | 同上 intersect | `300.0`（`plan:224`） | `3×10×10 = 300` | ✅ |
| 7 | 同上 union | `1700.0`（`plan:225`） | `1000+1000−300 = 1700` | ✅ |
| 8 | chassis 布尔规模 | `34 union / 27 subtract`（`plan:453`） | `k_bool(` 出现 61 次（含 1 次定义）→ **60 个调用点**；`BooleanUnion` 34，`BooleanSubtract` 27 但其中 1 处是 `chassis.rs:574` 的 `if op ==` 守卫 → **34 个 union、26 个 subtract** | ⚠️ 差 1（27→26，总 61→60） |
| 9 | 任务 brief 数量 | `含 13 个任务 brief`（`plan:447`） | `^## T…brief` 小节 = **9 个**；覆盖任务 **11 个**（T7/T8/T9 合并）；总表 **12 行**（含 T0，T0 无 brief） | ❌（13 不存在） |
| 10 | T1 期望通过数 | `期望 2 passed`（`plan:192`） | `send_sync.rs` 自身 2 个 `#[test]`（`plan:165-179`），`primitives.rs` 至少 box+cylinder 2 个 → **≥4** | ❌ |
| 11 | T3 测试数 | `写 5 个测试`（`plan:260`） | `plan:262-296` 列出 **6** 个 `#[test]` | ❌ |
| 12 | 选择器谓词数 | 表 `10 谓词`（`plan:90`）/ brief `11 谓词`（`plan:314`）/ contract `实现 10 个谓词` 但列 11 个（`contract:94`） | 枚举 **12** 变体（`lib.rs:87-118`）；去掉 `FromFeature` 应实现 **11** | ❌（三个数互斥） |
| 13 | 基线测试数 | `178`（`plan:27/199/204/306`） | `grep -rho "#\[test\]" crates/ --include=*.rs \| wc -l` = **178**（app 48 + kernel 51 + mcp 28 + assembly 28 + lang 11 + render 6 + math 5 + decompiler 1） | ✅ 当前值准确 |
| 14 | 82 件 | `82`（`plan:423`）；`33+26+23` | chassis 33、turbofan 26、porsche911 23 → **82**（`catia_volume_regression.rs:68`、`main.rs:6-8`） | ✅ |
| 15 | 下游 `BRepSolid` 消费点 | `48`（`plan:453`，归到 `pose_export.rs`） | 48 = chassis 18 + porsche911 11 + turbofan 16 + **pose_export 3** | ✅ 总数；❌ 归属（见 N7） |
| 16 | `chassis.rs` 行数 | `3204`（`plan:453`） | `wc -l` = **3204** | ✅ |
| 17 | 估算合计 | T1 2–3、T2 1–2、T3 2–3、T4 2–3、T5 3–4、T6 1–2、T7 2–3、T8 4–6、T9 3–4、T10 1、T11 1–2 | 串行总和 **22–33 天**；波次 2 并行后的关键路径 **19–27 天**（T1+T3+T5+T6+T7+T8+T9+T11）。spec 对同一范围的估时是 M15.1 1–2 周 + M15.2 2–3 周 + M15.3 3–4 周 + M15.4 1–2 周 + M15.7 2–3 周 = **9–14 周（45–70 天）** | ❌ plan 比 spec 自己的估时少一半以上 |
| 18 | 抽壳 `t=+2` 向外体积 | contract:55 `53776`（plan 未用） | 我按 104×84×52 − 400000 = 54272 反推不等，说明外表面在顶边不是简单盒式偏置（探针实测值）；因 plan 不使用该数，不列为矛盾 | ➖ 未复核（仅引用实测） |

**结论**：`plan` 里**所有几何断言数值（#1–#7）都正确**，这是上一轮评审修得最扎实的部分。错的是**规模计数与任务计数**（#8/#9/#10/#11/#12）和**估时**（#17）——这些恰恰是执行者用来判断"做完了没有"的口径。

---

## 4. trait 方法覆盖表

`GeometryKernelTrait` 全部 14 个方法 + plan 新增 3 个 = 17 个。cadrum 能力列依据 `cadrum-0.9.2/src/traits.rs`、`src/lib.rs`、`src/common/{boolean,mesh,surface}.rs`。

| # | 方法（`crates/aether-contracts/src/lib.rs`） | 现有默认实现 | OCCT 能否实现 | cadrum 对应 API | plan 有无交代 | 负责任务 |
|---|---|---|---|---|---|---|
| 1 | `create_box(dx,dy,dz,tag)` `:238` | 无（必实现） | ✅ | `Solid::cube(DVec3,DVec3)` `traits.rs:534`（裸值，非 Result） | ✅ `plan:187` | T1 |
| 2 | `create_cylinder(r,h,c,a,tag)` `:239` | 无 | ✅ | `Solid::cylinder(r, DVec3)` `:536` + `rotate`/`translate` `:153-154` | ✅ `plan:187`（center=底心，与解析 `make_cylinder_brep` 一致，`:1561-1574`） | T1 |
| 3 | `extrude_polygon(..., draft_deg, ...)` `:247` | 无 | ⚠️ 无拔模 API | `Solid::extrude(edges, dir)` `:593`；无 draft；替代是 `loft(sections, ruled=true)` `:699`。**仓内真有非零 draft**：`crates/aether-lang/src/evaluator.rs:553` 从 DSL 读 `draft`，`docs/challenge_exam/models/probe_draft.aether:2` 传 `draft = 1.5`；chassis 7 处 `extrude_polygon_exact` 需逐处核 | ❌ **全文无 `extrude` 字样**（Self-Review 只说"未覆盖 draft"） | **无** |
| 4 | `boolean_op(base,tool,op,tag)` `:256` | 无 | ✅ | `Solid::boolean(solids, clauses) -> Boolean<Solid>`，`.build()/.build_vec()` `traits.rs:764-767`、`common/boolean.rs:34-48` | ✅ `plan:212,231`（DNF 编码已按契约 D3 修正） | T2 |
| 5 | `apply_fillet(base,sel,r,tag) -> (u64, Option<Warn>)` `:263` | 无 | ✅ | `fillet_edges(&self, r, edges) -> Result<Self,Error>` `:644` | ✅ `plan:301`（但 selector 用临时逻辑，见 S8） | T3 |
| 6 | `apply_chamfer(base,sel,dist,tag)` `:270` | **`Ok(base_handle)` 静默 no-op** | ✅ | `chamfer_edges` `:657` | ⚠️ 只有一句"`apply_chamfer` 同理"（`plan:302`），没有测试、没有落进任务表 | T3（隐含） |
| 7 | `revolve_profile(...)` `:280` | `Err` | ✅ | `Solid::revolve(profile_edges, axis_origin, axis_dir, angle)` `:609`（角度用**弧度**；trait 是度，需换算） | ❌ 全文无 | **无** |
| 8 | `sweep_profile(...)` `:290` | `Err` | ✅ | `Solid::sweep(profile_edges, spine_edges, ProfileOrient)` `:676`；`ProfileOrient` `:213-245` | ❌ 全文无 | **无** |
| 9 | `loft_sections(...)` `:298` | `Err` | ✅ | `Solid::loft(sections, ruled)` `:699` | ❌ 全文无 | **无** |
| 10 | `mirror_solid(base,...)` `:301` | **`Ok(base_handle)` 静默 no-op** | ✅ | `Transform::mirror(self, origin, normal)` `:165`（inherent：`lib.rs:282`） | ❌ 全文无 → **默认实现会让 OCCT 后端静默不镜像** | **无** |
| 11 | `translate_solid(base,delta)` `:311` | **`Ok(base_handle)` 静默 no-op** | ✅ | `Transform::translate(self, DVec3)` `:153` | ❌ 全文无 → chassis 39 处 `make_box_at` 全靠它 | **无** |
| 12 | `apply_shell(base,sel,t,绽)` `:314` | 无 | ✅（符号语义已定） | `shell(&self, signed_thickness, open_faces)` `:630`；负数向内 | ✅ `plan:303`（含 no-op 不变量） | T3 |
| 13 | `query_selector(h,sel) -> Vec<u32>` `:321` | 无 | ✅（11 谓词；`FromFeature` 不可能） | `Face::{id,area,surface,center,project,iter_edge}` `traits.rs:456-504`、`Edge::{id,start_point,end_point,start_tangent}` `:315-325`、`iter_history -> [u64;2]` `:552` | ⚠️ T4 存在，但 **u64→u32 无映射**（S5）、`Face` 无 normal（S11）、谓词数三个版本（S11） | T4 |
| 14 | `export_snapshot(h,...) -> ConstructiveStepSnapshot` `:322` | 无（**必实现**） | ⚠️ 可拼但缺字段 | `Solid::mesh(iter, Tessellation) -> Result<Mesh,Error>` `lib.rs:257`；`Mesh{vertices:DVec3*,normals,indices:usize*,face_ids:u64*,edges:DVec3*(NaN 分隔)}` `mesh.rs:9-30`；**无 dihedral/convexity/provenance** | ❌ **全文无 `export_snapshot` / `mesh` 字样** | **无** |
| 15 | `solid_volume(h)`（新增，`plan:146`） | 默认 `Err` | ✅ | `volume(&self) -> f64` `:556` | ✅ `plan:146,186` | T1 |
| 16 | `is_watertight(h)`（新增，`plan:147`） | 默认 `Err` | ⚠️ 仅 sew 代理 | `Solid::sew(faces, tol)` `:716`；多壳假阴性（contract D6） | ✅ `plan:212,231` | T2 |
| 17 | `inertia(h) -> [[f64;3];3]`（新增，`plan:148`） | 默认 `Err` | ✅ | `inertia(&self) -> DMat3` `:564`（world origin / 单位密度） | ✅ `plan:304` | T3 |

**覆盖率：17 个方法里 plan 明确交代 10 个、含糊 2 个（chamfer、selector 的 id 域）、完全没交代 5 个（`extrude_polygon`/`revolve_profile`/`sweep_profile`/`loft_sections`/`mirror_solid`/`translate_solid` 中的 6 个 + `export_snapshot`）。** 其中 **3 个默认实现是静默 `Ok(base_handle)`**（#6/#10/#11）：如果 `OcctKernel` 只按 `plan:144` 写"除图元与 `solid_volume` 外全部 `Err`"，那 T7/T8 迁移后 `translate_solid` 会**直接返回 Err 而不是平移**；如果执行者为了"让 aether-app 编过"改用默认实现，就会**静默不平移**。两条路都是错的。

---

## 5. 既有测试冲突表

前提：`AutoKernel` 若要成为产品内核（S1 的 A 方案），下列断言会变红；若保持现状（B 方案），下列测试继续绿但**证明产品没换后端**。两条路的"谁负责改"都必须写进 plan——现在没有。

| 测试文件 | 会失败/失效的具体断言（行号） | 为什么 | 该由谁改 | plan 有对应任务/写域？ |
|---|---|---|---|---|
| `crates/aether-app/tests/capability_boundary_eval.rs` | `:45` `HybridGeometryKernel::new()`；`:57,93,121,152,199,233,266,296,317,326,329,363,375,409,420,422,565` **17 处 `get_solid`**；`:95` `blind_faces == 8`；`:122-125` `obl_exact_faces == 7` + `ELLIPSE`；`:153-157` `cross_exact_faces >= 9` + `B_SPLINE_CURVE_WITH_KNOTS`；`:200-204` `exact_cnt == 6 + n_holes`；`:297-298` `warn_opt.is_some()` 且 `fallback_r < 6`；`:330` `over_thick_sh.is_err()`；`:333` `st_sh.volume == 73_068.0`；`:378/427` `exact_brep.is_some()` | 全是**解析内核**的能力边界（exact B-Rep 面数、自愈回退、40 段 revolve 弦高）。`AutoKernel` 没有 `get_solid`（具体类型方法，`tessellator.rs:54`），编译即失败；即便改成 trait 调用，`exact_brep` 面数在 OCCT 上不存在 | 未指定 | ❌ 无任务、无写域（T6 只"新增" `export_roundtrip_gate.rs`） |
| `crates/aether-kernel/tests/shell_export_honesty.rs` | `:55-59` `shell_st.solid.exact_brep.is_none()`；`:96-110` `parsed.faces.len() == shell_faces`（导出 STEP 必须带抽壳网格的面数）；`:124-139` "未抽壳的盒必须仍是 `MANIFOLD_SOLID_BREP`" | 这个文件**把 P0-1 的"诚实降级"（抽壳体声明无解析 B-Rep、STEP 写 FACETED_BREP）钉成预期**。Phase 15A 的目标是"抽壳导出写原体已修"，正确状态应是"抽壳体导出 `MANIFOLD_SOLID_BREP` 且体积 49792"——那会让 `exact_brep.is_none()` 和 `parsed.faces.len() == shell_faces` 两条同时失效 | 未指定 | ❌ 无任务、无写域 |
| `crates/aether-app/tests/catia_volume_regression.rs` | `:64` `EXPECTED_EXACT_PARTS = 75`、`:66` `EXPECTED_FACETED_PARTS = 7`、`:276-289` 两个 `assert_eq!`、`:284-289` `75+7 == 82`、`:105` `KNOWN_FAILURE_MEASURED_DELTA_PCT = 2.5743`、`:108` `DELTA_DRIFT = 0.9`、`:342` 已知失败件的 `volume_tol_pct`、`:355-363` 漂移 < 0.9% | 82 件一旦有 7 件从 `FACETED_BREP` 转成 `MANIFOLD_SOLID_BREP`（spec M15.7 的目标"FACETED 归零"），`75/7` 立刻变；已知失败件若被修好，`:347-354` 的 "必须仍然失败" 直接反了 | **T11 "基线重采"** | ⚠️ T11 brief 说"基线重采"，但 T11 写域 `docs/evidence/`（`plan:97`）**改不了这个测试文件里的常量**；`plan:23` 又禁止放宽容差 → 死锁 |
| `crates/aether-app/tests/spec_parameterization_eval.rs` | `:47` `SPEC_DRIFT_REL_TOL = 1e-7`；`:132-136` `unique_step_files` 必须等于 fixture；`:146-154` **`exact_brep_parts` 必须等于 fixture（chassis 31 / turbofan 23）**；`:208-217` **`FACETED_BREP` 计数必须等于 fixture（2 / 3 / 2）**；`:260` 每个 blisk `exact_brep.is_some()`；`:1482-1500` 摇臂 `exact_brep.is_some()` + `exact 圆柱面数 >= sill_hole_count`；`:379-448` 三总装 82 件逐件体积 | 换成 OCCT 后 `exact_brep` 恒 `None`、`exact_brep_parts` 从 31/23 变 0、`FACETED_BREP` 计数变；解析后端的 revolve 有 0.41% 弦高误差（`capability_boundary_eval.rs:399` 自述），OCCT 是真解析 → 1e-7 的 82 件体积几乎必然漂移 | 未指定 | ❌ 无任务 |
| `crates/aether-app/tests/fixtures/spec_baseline_volumes.json` / `catia_volume_baselines.json` | `spec_baseline_volumes.json` 记 `chassis.exact_brep_parts: 31 / faceted_parts: 2`、`turbofan: exact 23 / faceted 3`、`porsche: exact null / faceted 2`；`catia_volume_baselines.json` 记 `faceted_parts: 7`、82 行 CATIA 体积 | 与上两行同源；`AETHER_VOLUME_BASELINE=1` 重采会改它（`catia_volume_regression.rs:82,366-369`），但 `plan:23` 禁止放宽，重采等于改基线 | T11（但写域不含 fixtures） | ⚠️ 写域不含 `crates/aether-app/tests/fixtures/` |
| `crates/aether-app/tests/chassis_boundary_eval.rs` | `:36-48` `damp.has_exact_brep && sill.has_exact_brep`、`:59` `report.exact_brep_parts`；`:208` `valid_spring.exact_brep.is_some()`；`:239/247` `arb_ok.exact_brep.is_some()` | chassis 迁 OCCT 后 `has_exact_brep` 恒 false、`exact_brep_parts` 变 0；弹簧件在 OCCT 后端**没有对应 trait 方法**（§4 #8） | 未指定 | ❌ 无任务 |
| `crates/aether-app/tests/golden_cad_benchmarks.rs` | `:132` `query_selector` on evaluate 结果；`:409` 健康响应含 `AETHER-KERNEL-L6`；`:418-436` `/api/evaluate` → `/api/snapshot/1/binary` → `/api/export/stp` 的完整链路，`:432` STEP 含 `CYLINDRICAL_SURFACE` | 走 `LiveAppBackend` → `McpWorkspaceState`（具体内核）。导出链路 `tools.rs:1475-1488` 直接吃 `BRepSolid`，OCCT 体没有 | 未指定 | ❌ 无任务 |
| `crates/aether-mcp/src/tools.rs`（`#[cfg(test)]`）+ `tools.rs:302` | `active_solid(state) -> Option<Arc<StoredSolidState>>`；导出 `StepPart21Writer::compile_brep_solid_to_stp_string(&solid)` `:1487-1488` | 产品内核持有者与导出权威都在这里；**`crates/aether-mcp/` 不在任何任务写域** | 未指定 | ❌ 无写域（S1） |

---

## 6. 与上一轮 12 条阻断项的对照

| 编号 | 上一轮的断言 | plan 的处置 | 结论 | 备注 |
|---|---|---|---|---|
| B1 | `RefCell<Vec<Solid>>` 编不过，必须 `Mutex<HashMap<u64,Solid>>` | `plan:9,142`、contract D1、T1 全文用 `Mutex`；`fallbacks` 也改 `Mutex<Vec>` + 返回 `Vec`（`plan:345`，D2） | ✅ **已修正** | 与 contract D1/D2 一致 |
| B2 | `Solid::boolean` 是惰性 `Boolean<S>`，需 `.build()`；union/intersect 编码写错 | T2 `plan:231` "按契约 D3 的编码，`.build()`"；三种运算都测（`plan:223-225`） | ✅ **已修正** | cadrum `common/boolean.rs:34-48`、`traits.rs:764-767` 核对通过 |
| B3 | T3 测试签名与 trait 不匹配（裸 `u64` vs `&SemanticSelectorContract`）；缺 selector 任务 | T3 测试改成 `apply_fillet(plate, &top_edge_selector, 49.0, "r49")`（`plan:271-272`），与 `lib.rs:263-269` 一致；新增 T4（`plan:90`） | ✅ **已修正** | 但引入 S8（临时 selector 无替换任务）与 S5（id 域） |
| B4 | 40 mm 圆角在 50 mm 板上不会 Err；负向改 r=60，加 r=49 正对照 | `plan:269-273` 用 r=49 Ok / r=60 Err(`contains("Fillet")`) | ✅ **已修正** | cadrum `Error::Fillet` Display 含 "Fillet"（`common/error.rs:70`），断言成立 |
| B5 | 30 mm 抽壳在开顶盒上可行；负向改封闭盒 −30，并加"体积必须显著变化"不变量 | `plan:283-290` 两个测试；`plan:303` 加 `|v_out−v_in|/v_in < 1e-6 → Err`；负向用封闭盒 | ✅ **已修正** | 阈值 1e-6 合理；注意该不变量会把"极薄抽壳"误判（现有用例最小相对变化 ~1e-3，安全） |
| B6 | "相切"工具实际嵌入 10 mm；轴心改 x=110 | `plan:240-250` 用 `center=[110,40,-5]` 并写注释 | ✅ **已修正** | 数值复核 #3 通过 |
| B7 | cadrum 无 watertight API；`clean()` 无关；`sew` 多壳假阴性 | contract D6 三件套：`sew` 代理 + 文档限制 + 导出往返门 + `all_watertight` 重定义；T2/T7 引用 | ⚠️ **修正但未落全** | `all_watertight` 重定义要求"写进 `main.rs` 输出"，但 `main.rs` 不在 T7 写域（N9）；导出往返门要有 trait 导出接口（S4） |
| B8 | 缺桥；T4 测试是占位符；Files 漏 Cargo.toml；解析内核未实现新方法 | T5 给桥二选一并推荐 B2（`plan:376-379`）；4 个具名测试（`plan:350-373`）；T5 Files 含 `aether-kernel/Cargo.toml`；T1 Step 4 给解析内核实现三个新方法（`plan:189`） | ⚠️ **部分修正** | handle 命名空间未定义（S3）；`export_snapshot` 未处理（S2）；测试体仍是注释（`plan:360-373` 全是 `//`） |
| B9 | 缺 feature gate / `--no-default-features` / CI 任务 | 新增 T10（`plan:91,322-334`） | ❌ **修正但引新错** | 见 S6：验收命令不成立、顺序死锁、写域不足、"CI 加 rust-cache"与现状重复（`ci.yml:23` 已有） |
| B10 | chassis 规模低估；应拆 3 个任务；`faceted_parts` 字段不存在；`k_bool` 守卫 | 拆成 T7/T8/T9（`plan:94-96`）；`plan:412` 明写"`faceted_parts` 不存在"；`plan:414` 提到 `ERR_NO_OP_BOOLEAN`；规模数字更新为 3204/34/27/48 | ⚠️ **部分修正** | 拆任务做了，但迁移**机制**仍错（S9）、写域自相矛盾（N8/N9）、布尔计数差 1（N10）、48 的归属错（N7） |
| B11 | `inertia()` 参考点/单位未写 | contract D5 + T3 `inertia_is_about_world_origin_at_unit_density` + `plan:304` `DMat3 → [[f64;3];3]`、文档写死 world-origin/unit-density | ✅ **已修正** | 数值 #4 复核通过 |
| B12 | `shell` 正负号未定义，测试抓不到"整体大 2 mm" | contract D4 + `plan:303` 传 `-thickness.abs()` + 测试断言 bbox 不变 **且** 体积 == 49792 | ✅ **已修正** | 数值 #2 复核通过 |

**净结果：12 条中 8 条真修好（B1/B2/B3/B4/B5/B6/B11/B12），3 条部分修（B7/B8/B10），1 条修出新错（B9）。同时新引入 11 条阻断项（S1–S11）。**

---

## 7. 我无法静态判断的

1. **冷构建可复现性**（contract:104-106 的未验证项）：`cl.exe` 编 `ffi.cpp` 无诊断失败是上一轮观察到的；我没跑 cargo，无法判断现在能否复现，也无法验证 `G:/newcad/target` 里的 OCCT 缓存状态。**这条只能由 T1 Step 1 定，且它确实是整个计划的单点故障**（`plan:158` 已正确写成"若失败，停止"）。
2. **契约里所有 OCCT 行为实测值**（`53776` / `384_000` / `-40 → Ok 400000` / `r=49.9 Ok` / `r=50 Err` / `Iyy=4.4166e11` / STEP 2.9e-16）：我按 contract 引用，未复跑。复核过的只有能用纯算术独立推出的那些（§3 #1–#7）。
3. **`BRepSolid → STEP → cadrum::read_step` 的跨后端误差**（contract:107 未验证项）：无法静态判断。⚠️ 但 T5 的 `the_bridge_preserves_volume_within_1e_9` 把它设成 1e-9 硬门禁，而 contract 只说"预期 1e-15 量级"。**如果实测超 1e-9，T5 会卡住**——plan 在 `plan:452` 写了"若 B2 误差 > 1e-6 回 Lead 改设计"，但测试断言用的是 **1e-9**，两者不一致（`plan:366` vs `plan:452`）。这是我能静态发现的**内部矛盾**，不是外部不确定。
4. **OCCT 对 chassis 真件的布尔/圆角/抽壳行为**：33 件里有铸件、薄壁、共面合并、相切特征；`k_bool` 的 `ERR_NO_OP_BOOLEAN`（`|dV| < 1e-3`）在 OCCT 下会触发多少次，只能实测。plan:414 只说"迁移后要判断"，没给判据。
5. **CI（ubuntu）能否构建**：Linux 预编译资产存在（contract:108），但 Actions 未实跑；`crates/aether-app/tests/` 的 `opt-level=2` profile 设置（`Cargo.toml` 的 `[profile.dev.package.*]`）在 CI 上会让测试编译更久，叠加 OCCT 首次下载，"`timeout-minutes: 90`"够不够无法判断。
6. **`AutoKernel` 的 `Send + Sync`**：静态看成立（`HybridGeometryKernel` 内部 `RwLock`、`OcctKernel` 内部 `Mutex`、`fallbacks` `Mutex`），但 `AutoKernel::new()` 若持 `Box<dyn ...>` 需显式 `+ Send + Sync`；这一行 plan 没写，我无法判断执行者会不会写对。
7. **`crates/aether-app/tests/support/mod.rs` 的并发 scratch 目录**（`capability_boundary_eval.rs:162`、`spec_parameterization_eval.rs:60-79`）：注入 OCCT 后端后是否产生新的跨进程竞争，静态看不出。
