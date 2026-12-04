# T2m 独立审查报告（OCCT 网格 / 面边元数据 / `export_snapshot`）

- **被审提交**：`27bfbab` `feat(kernel-occt): mesh and metadata channel for OCCT solids`（分支 `task/t2m`，parent `113aa9c`；已合并为 master `0dfebb3`）
- **审查者**：`t2m-review`（独立 subagent，未参与 T2m 实现）
- **日期**：2026-12-05
- **审查基线**：worktree `/g/newcad/.worktrees/t2m` @ `27bfbab`。已核对合并后的 master（审查时 `92ac06b`）：T2m 的 `src/mesh.rs`、`src/metrics.rs`、`tests/mesh_metadata.rs` 与 `27bfbab` **逐字节相同**（`git diff 27bfbab master -- <这三个文件>` 为空），merge `0dfebb3` 只带入了 T2m 的 4 个文件。

## 结论：PASS

## 复现结果（命令 + 真实输出片段 + 用的 target 目录）

**私有 target 目录**：`CARGO_TARGET_DIR=G:/newcad/target/t2m-review-private`（未复用共享 `G:/newcad/target`；cadrum 冷编约 2 min）。完整原始日志：`G:/newcad/target/t2m-review-private/gates.log`（未提交）。环境 `OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`TMP/TEMP=G:\newcad\target\tmp`、Rust 1.99.0，test 一律 `-j 1`、clippy `-j 2`。

### 1) 写域与 diff 形状

```text
$ git show --stat 27bfbab
 crates/aether-kernel-occt/src/mesh.rs            | 296 +++++++++++-
 crates/aether-kernel-occt/src/metrics.rs         | 485 +++++++++++++++++
 crates/aether-kernel-occt/tests/mesh_metadata.rs | 641 +++++++++++++++++++++++
 docs/evidence/T2m.log                            | 588 +++++++++++++++++++++

$ git show --numstat 27bfbab
283  13  crates/aether-kernel-occt/src/mesh.rs
485   0  crates/aether-kernel-occt/src/metrics.rs
641   0  crates/aether-kernel-occt/tests/mesh_metadata.rs
588   0  docs/evidence/T2m.log
```

- 只改 brief 允许的 4 个文件，无越界（`lib.rs`/`topology.rs`/`selector.rs`/`Cargo.toml`/契约均未动）。
- **`metrics.rs` 是纯追加：删除列 = 0**。新增块插在既有 `#[cfg(test)] mod watertight_shell_cases` 之前（clippy `items_after_test_module` 所致），T1 的 `solid_metrics` 与 T2 的两个 watertight 测试逐字未改。
- `mesh.rs` 的 13 行删除全是把三个 `Err("T2m: not implemented yet")` stub 换成实现（`git show` 已逐行核对）；`tests/mesh_metadata.rs` 为新建文件。
- 分支上 `113aa9c..27bfbab` 恰好 **1 个 commit**。

### 2) 门禁（私有 target，本人独立重跑）

```text
=== FMT ===
FMT_EXIT=0

=== CLIPPY ===
$ cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 03s
CLIPPY_EXIT=0

=== TEST_PKG ===
$ cargo test -j 1 -p aether-kernel-occt
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1m 58s
     Running tests\mesh_metadata.rs ...
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
   （逐套件：lib 6 + boolean_step 9 + fatal_defects 7 + mesh_metadata 5 +
     primitives 3 + selector 23 + send_sync 2 + watertight 2 = 57 passed / 0 failed）
PKG_EXIT=0

=== TEST_WS ===
$ cargo test -j 1 --workspace
    Finished `test` profile [unoptimized + debuginfo] target(s) in 5m 00s
WS_TOTAL_PASSED: 235        （本人用 awk 对全日志按套件求和）
WS_FAILED: 0                （`grep -c "test result: FAILED"` = 0）
ignored 合计: 0
WS_EXIT=0
```

`235 − 57（本 crate，其中 52 个既有 Phase 15 测试 + 5 个 T2m 新增）= 178`，与 handover §8 的“既有 178 全绿”一致。与 T2m.log §8/§9.2 的声明完全吻合（不是只信日志）。

### 3) `--nocapture` 实测数字（独立复现 T2m.log §7）

```text
[T2m] determinism: vertices=24, triangles=12, edge_polylines=105 floats repeated equally
[T2m] angular deflection 0.5 rad -> 62 vertices / 48 triangles; 0.2 rad -> 90 vertices / 76 triangles; edge_polylines 180 -> 180 floats
[T2m] default tessellation: vertices=62, triangles=48, face_ids=48, faces=7, edge_polylines=180 floats,
      polyhedral volume=399370.480485 mm^3 (analytic 399381.946711)
[T2m] snapshot: volume_after=400000.000000000 mm^3, area=34000.000000000 mm^2,
      com=[50.000000000000014, 40.0, 25.000000000000004],
      bbox=[-1e-7, -1e-7, -1e-7]-[100.0000001, 80.0000001, 50.0000001],
      faces=6, edges=12, watertight=true, execution_time_ms=5.583
[T2m] box metadata: 6 faces, 12 edges, area_sum=34000.000000000 mm^2, length_sum=920.000000000 mm,
      dihedral=270.000000 deg (all Convex), dense face ids {1, 2, 3, 4, 5, 6};
      cylinder metadata: 3 faces (lateral r=12), 3 edges (2 rims + 1 seam, rim 75.390412 mm vs 2*pi*r 75.398224)
test result: ok. 5 passed; 0 failed
```

与 T2m.log §7 的数字逐项一致（execution_time_ms 是计时，5.45→5.58 ms 属正常抖动）。

### 4) 逐条核对（读代码，不读日志）

**契约 D9.1（`Mesh` → `TessellatedSolidContract`，6 字段）**

| 契约字段 | 实现位置 | 核对结论 |
|---|---|---|
| `positions` | `mesh.rs:259-264` | `Mesh.vertices` 每顶点 3 个 `f64 as f32`，按表映射 ✅ |
| `normals` | `mesh.rs:259-264` | `Mesh.normals` 同长度逐顶点映射，且先校验 `normals.len()==vertices.len()` ✅ |
| `indices` | `mesh.rs:266-276` | 先判越界 `index >= vertex_count → Err`，再 `u32::try_from`（不截断）✅ |
| `triangle_face_ids` | `mesh.rs:278-286` | **逐个走 `topology::FaceIndex::id_to_u32`**；查不到 → `Err(...missing from the dense face index...)`，**不会静默填 0，也不 `as u32`** ✅（另 `metrics.rs` 的 `face_id`/`edge_id` 同样走 `FaceIndex`/`EdgeIndex`） |
| `edge_polylines` | `mesh.rs:288-293` | `Mesh.edges`（cadrum 文档确认 NaN 分隔折线）→ 3 个 f32/点，`DVec3::NAN` 变三个 NaN，**NaN 分隔保留** ✅（契约 D9.1 明确要求；跨后端布局风险见后节） |
| `dist_to_intersection` | `mesh.rs:295-305`、模块文档 `mesh.rs:19-26` | `vec![0.0; vertex_count]` 每顶点一个，**全 0 占位**；模块文档、字段注释、T2m.log §5 三处写明“cadrum 无来源、占位、不得当几何读” ✅ |

**契约 D9.2（面/边元数据，8 个“不可实现/需自算”字段）**

| 字段 | 实现位置 | 核对结论 |
|---|---|---|
| `Face.provenance_feature` | `metrics.rs:200-202` | 显式 `String::new()` + 注释“cadrum 无 feature 标签”，测试 5 逐面显式断言 `==""` ✅（非碰巧） |
| `Face.is_inner_cavity` | `metrics.rs:200-202` | 显式 `false` + 注释“无壳归属”，测试 5 逐面断言 `!is_inner_cavity` ✅ |
| `Face.normal` | `metrics.rs:166-170` | **`Face::project(Face::center()).1`**（cadrum 文档：第二分量是 outward normal），非有限值 `Err` ✅ |
| `Face.bbox_*` | `metrics.rs:112-144` + `191` | 由同一次 `Solid::mesh` 的三角形按 `Mesh.face_ids` **按面聚合**（`HashMap<u64,(min,max)>`，键是 cadrum 面 id），不是整个实体 bbox；缺面退化为质心点框并写明 ✅ |
| `Edge.length_mm` | `metrics.rs:474-501` | `Edge::approximation_segments` **折线弦长求和**（闭合边补末段弦）；不是端点距离——圆柱脚边实测 75.390412 vs 2πr=75.398224，若用端点距离（闭合边起末点重合）会是 0 ✅ |
| `Edge.midpoint_mm` | `metrics.rs:417-467` | 折线**弧长中点** + `Edge::project` 吸附到真实曲线（与 T4 `T4.log §13.5` 同算法；注释说明 selector 版本私有、本任务不许改 `selector.rs`）✅ |
| `Edge.dihedral_angle_deg` | `metrics.rs:320-348` | **复用 T4 `selector::probe_edge_convexity`** 的 Convex/Concave 符号，再按解析后端**外二面角**换算 `180±法向夹角`；盒棱实测 **270°（凸）**，与 `brep.rs:854-861` 的 `180 ± bend`、`>180.5 → Convex` 约定一致 ✅（任务书正文写“盒=90°”是文字错误，见问题清单 P8） |
| `Edge.convexity` | 同上 + `245-257` | 探针 `Some(Convex/Concave)` 直接采用；`SmoothTangent→180°`；探针拒判时走角度回退：法向夹角 ≤0.5° → SmoothTangent，否则 **`Err`（绝不猜符号）** ✅ |

**契约 D7.3（id 映射）**

- `triangle_face_ids`、`face_metadata.face_id`、`edge_metadata.edge_id`、`adjacent_face_ids` 全部经 `topology::FaceIndex/EdgeIndex` 的稠密 1 基映射；索引缺失即 `Err`。
- `face_metadata_from` 还断言 dense id 必须等于 `iter_face()` 序号（`metrics.rs:159-165`），`edge_metadata_from` 同理（`229-236`），末尾再校验长度一致——**同一 handle 版本内与 `query_selector` 映射一致**。
- 交叉断言真实存在：`tests/mesh_metadata.rs:437-450` 把 `face_metadata` 的 id 集合与 `query_selector(Faces, SurfaceKind(Any))` 的集合 **assert_eq**，并额外断言等于 `{1..=6}`。我在 `cargo test --nocapture` 下看到打印出的 dense ids 就是 `{1,2,3,4,5,6}`。

**brief 的 5 个测试与断言纪律**

| 要求 | 核对 |
|---|---|
| `mesh_maps_to_the_contract_with_default_tessellation` 不得硬编码 62/144/48 当断言 | ✅ 只在 `println!` 记录（62/48/48 与 R4 旧实测一致，仅记录）；断言是结构不变量 + 独立体积不变量 |
| `tighter_angular_deflection_adds_vertices` 只断言“更多” | ✅ `fine_vertices > coarse_vertices`（90>62），无具体顶点数断言；另断言 `angular <= 0.2`、`relative_linear`、linear 继承默认 |
| `mesh_is_deterministic_on_the_same_solid` 用 `to_bits()` 逐元素比 | ✅ `positions`/`normals`/`edge_polylines` 都转 `to_bits()` 后 `assert_eq`；`indices`/`triangle_face_ids` 直接逐元素相等（NaN 分隔符按位模式比较也相等） |
| `face_and_edge_metadata_are_populated` 的 `face_id 集合 == query_selector(全部面)` | ✅ 见上，真实存在（T4 移来的 D7.3 交叉断言） |
| `export_snapshot` 的 `volume_before_mm3 == 0.0` 占位显式断言并注明 AutoKernel 覆盖 | ✅ `tests/mesh_metadata.rs:576-595`：`assert_abs_eq(before, 0.0, 0.0, ...)` + `delta == after`，注释明写“AutoKernel (T5) overwrites both (contract D16 inference 3)”；`mesh.rs:192-197`、`T2m.log §5` 同样写明 |
| `occt_default_tessellation().deflection_angular ≤ 0.2 rad` | ✅ 常量 `0.2`（`mesh.rs:73`），测试断言 `<= 0.2` |
| 有无断言被放宽/删除 / `#[ignore]` / 硬编码“刚好通过”值 / “OCCT Ok 就当对” | 本次提交未改动任何既有测试（无删除、无放宽）；全文无 `#[ignore]`；新测试的期望值都是解析常量（34000/920/400000/2πr/618.05…）或结构不变量，不是“刚好通过”；成功路径都有独立量值复验（网格多面体体积、面和/边和、法向/切线单位长、bbox 并集、`query_selector` 交叉），不是“OCCT 返回 Ok 就算对”。唯一偏松的是测试 1 的 2% 体积容差，见问题清单 P2 |

**证据日志**

- `docs/evidence/T2m.log` **在 commit 里**（588 行）。
- 含**失败测试原始输出**：§1.1 RED-1（`E0432` 编译失败原文）、§1.2 RED-2（5 个测试逐一 panic 的原文 + `test result: FAILED. 0 passed; 5 failed`）。
- 含通过后计数（§8.2 57、§8.3 235/0）与实测数字（§7），并如实记录了与 brief 的偏差（§9.1 270° vs 90°、§9.2 测试总数 230→235、§9.3 `edge_polylines` 布局风险）——这些偏差我逐条复核，均为**如实记录且判断正确**。

## 问题清单

> 未发现需要打回的实现缺陷。以下按严重度排列；P1 是给 Lead 的集成风险（不是 T2m 实现错误，单独写在下一节）。

- **P1（契约缺口 / 集成风险，非 T2m 判错）`edge_polylines` 两个后端两种布局**：解析后端 stride-7（起终点 + edge_id、无 NaN），OCCT 后端 NaN 分隔折线、无 edge_id；GUI 按 stride-7 解析。详见下一节。按任务要求**不因此判 CHANGES_REQUIRED**。
- **P2（轻微）测试 1 的体积容差 2% 过松**：`tests/mesh_metadata.rs:230-234` 断言网格多面体体积与解析值相对差 < 2%（实测 2.87e-5）。注释声称“2-facet prism fillet 或过期网格过不了”，但按几何估算 2-facet 近似只差约 0.06% 体积，2% 容差**并不能**区分它；建议把容差收紧到如 `1e-3`（实测仍按 3 个量级通过）。这不影响任务书要求（brief 未要求体积断言），属于“断言比注释弱”。
- **P3（轻微）闭合边中点与长度处理不对称**：`edge_polyline_length` 有“GCPnts 漏掉闭合点则补末段弦”的逻辑，`polyline_midpoint` 没有。对 r=12 圆柱脚边实测采样已含闭合点（长度误差 1.04e-4 与理论 `(θ/2)²/6` 吻合，且远小于“漏一段”的 0.8%），所以**当前无可观测偏差**；但若未来某 OCCT 版本漏点，中点会偏半个采样段。建议把闭合段补弦逻辑抽成两处共用（或注释说明中点无需该修正）。
- **P4（轻微）`dihedral_angle_deg` 没有有限性校验**：`edge_metadata_from` 对 `length_mm`/`midpoint`/`tangent` 都做了有限值处理，但 `dihedral_angle_deg` 直接写入。正常路径由 `probe_edge_convexity` 保证单位向量（其文档明确退化法向会 `Err`），风险很低；仅在“探针返回 Ok 但法向退化”这一不可能组合下会写 NaN。建议顺手加一行有限性 `Err`。
- **P5（记录）`export_snapshot` 的 metrics 与 mesh 来自两次加锁**：`export_snapshot` 先 `solid_metrics()`（一次加锁）再 `with_solid(handle, …)`（第二次加锁）。当前 OCCT 特征操作都是 `insert_new` 返回**新 handle**（`features.rs:61` 等），同一 handle 的几何不可变，因此实际不会出现版本错配；但函数文档里“same version”的保证严格说只覆盖 `main_solid_mesh`/`faces`/`edges`。属文档措辞，不是 bug。
- **P6（记录/性能）每条 2-临面边都调用一次 `probe_edge_convexity`**，而该公共入口内部每次重建邻接（探针为 T4 公共 API，T2m 写域不能改）。复杂度约 `O(E·F·E)` 而非日志 §9.7 写的 `O(E²)`；盒/圆柱/r6 圆角体实测 `export_snapshot` 5.4–5.6 ms，远未成为问题，但大装配（数百面）需要 T4.5/T5 暴露“邻接只建一次”的探针入口。日志已如实提示，不构成缺陷。
- **P7（记录）契约 D16 #17 的“`Tessellation` 由调用方指定”无法经冻结的 trait 满足**：`GeometryKernelTrait::solid_mesh(h)` 没有 tessellation 参数。T2m 提供了 `pub fn mesh_with_tessellation(...)` 作为测试/离线入口，产品路径固定 `occt_default_tessellation()`，并在 `T2m.log §10` 明确记录了这一点。实现已做到契约允许的最大程度；需要 Lead 在某次契约修订时决定是加 trait 参数还是改 D16 措辞。
- **P8（记录，非缺陷）任务书说“盒 `dihedral_angle_deg` 是 90°”，实现是 270°**：`brep.rs:854-861` 是外二面角约定（凸 270/凹 90），T4 也按此文档化（`T4.log §13.3`），下游 `aether-assembly/src/dfm.rs`（`<170` 判内尖角）、`healing.rs`（`|dihedral−180|≥15`）都依赖该约定。实现按 270° 正确，任务书正文文字应更正（T2m.log §9.1 已记录并给出理由）。
- **P9（记录）`dist_to_intersection` 的占位语义与解析后端哨兵不同**：解析后端无交线时填 `999.0`（`brep.rs:2171-2173`），OCCT 全 0。契约 D9.1 明确要求 OCCT 填 0 并写占位，实现照做；目前全仓库没有 Rust/TS 消费者读取该**值**（只做二进制搬运/解码），暂无影响；将来若有渲染混合场消费方，需要知道“解析=距离、OCCT=无场”的语义差。

## 给 Lead 的 blocking 风险（尤其 `edge_polylines` 跨后端布局）

**事实（三处互不相同的“权威”）**

1. **契约 D9.1**（`docs/evidence/T15.0b_contract.md:140`）要求 OCCT 侧：`Mesh.edges: Vec<DVec3>`（NaN 分隔）→ 保留 NaN。T2m 照此实现（`crates/aether-kernel-occt/src/mesh.rs:288-293`）。
2. **既有解析后端**（`crates/aether-kernel/src/brep.rs:2188-2197`）：每条边 **7 个 f32** = `start.xyz, end.xyz, edge_id as f32`，一条边一段直线，**没有 NaN**。
3. **契约结构本身的 mock**（`crates/aether-contracts/src/lib.rs:499`）与 **GUI 消费者**都按 stride-7：
   - `apps/workbench-ui/src/lib/meshSource.ts:26` 注释：`Flattened [x0,y0,z0,x1,y1,z1,edge_id, ...]`；
   - `apps/workbench-ui/src/components/Viewport3D.tsx:213-224`：`segmentCount = floor(ep.length / 7)`、`i += 7`，每条记录取前 6 个浮点画线段、跳过第 7 个；
   - `apps/workbench-ui/src/providers/aerospaceValveMockProvider.ts:38-58` 的 mock 也是 stride-7。

**后果**：一旦 OCCT handle 的快照走到 GUI（T5 `AutoKernel` 的 `export_snapshot` 按 D16 #15 “跟随 handle”，再经 T10b2/`--features occt` 接线），`Viewport3D` 会把 NaN 分隔符当坐标、把第 7 个浮点错位当下一段起点 → **边线叠加层基本丢失/画出 NaN 垃圾**（首段以外的折线都会被错位；three.js 收到 NaN 顶点）。GUI 现有的 `workbench.test.ts` 只测解码 mock 包（7 floats），**没有任何测试喂 OCCT 网格**，所以测试不会报警。

**今天是否已坏**：否。当前 `crates/aether-app` 里 grep 不到 `OcctKernel`/`AutoKernel`（只有解析内核路径），GUI 不可能收到 OCCT 快照；这是**潜伏风险**，在 T5/T10b2/T11 接线后才会实际触发。

**定性：这是契约 D9.1 的缺口，不是 T2m 的实现错误。** D9.1 只写了“cadrum 的 NaN 折线怎么映射”，没有把 `TessellatedSolidContract.edge_polylines` 的**唯一规范布局**定下来，也没提到已有 stride-7 消费者；契约结构里的 mock 自己又用了 stride-7。T2m 严格照 D9.1 做，并已在 `T2m.log §9.3`（第 517-531 行）主动向上暴露该风险。

**谁该修、代价多大（供 Lead 决策）**

| 方案 | 改动 | 代价 | 评价 |
|---|---|---|---|
| **A. 把契约定为 stride-7**（推荐，最便宜） | 契约 D9.1 改一句；T2m 侧 `contract_from_mesh` 改为“每条边的首/末点 + 稠密 edge_id”（需在 mesh 路径建 `EdgeIndex`）；同文件测试去掉“必须有 NaN”、改为校验 stride/edge_id，证据日志补一段 | **≈0.5–1 h**（不含重跑门禁）；**不改 GUI、不改解析后端、不动 178 个测试** | 与 mock、解析后端、GUI 三方现状一致；代价是 OCCT 圆弧边退化为弦（解析后端今天也是弦，可接受） |
| B. 把契约定为 NaN 折线 | 解析后端 `brep.rs:2188-2197`、GUI `Viewport3D.tsx` + `meshSource.ts` + mock provider、相关 GUI 测试一起改；Rust 侧无测试钉死布局（已 grep 确认） | **≈0.5–1 天**，且要回归 GUI/workbench 测试 | 保留 OCCT 曲线边精度，但改动面大、跨任务/跨语言 |
| C. 让 GUI 按 NaN 嗅探布局 | 只改 `Viewport3D.tsx`（检测 NaN → 按 polyline 画）+ 测试 | ≈1–2 h | 一个契约字段两种含义，长期技术债，不建议 |

**给 Lead 的建议**：把“`edge_polylines` 布局唯一化”作为一个**明确的阻塞项**排进 T5/T10b2/T11 之前（推荐方案 A，T2m 作者做小修或由其继任者改）；在 T11 的 `--features occt` GUI 验收里加一条“边线叠加层非空且无 NaN”的断言/截图。**不要**因为这个回滚 T2m：实现是照契约做的，回滚也修不掉契约缺口。

## 我无法判断的

1. **契约作者选 NaN 是否有意**：`T15.0b_contract.md` 的 D9.1 与 `CADRUM_API_SURVEY.md` §2.8 都只说“语义一致”，没有提及既有 `TessellatedSolidContract.edge_polylines` 的 stride-7 事实；无法判断这是有意允许两种布局，还是漏看了消费者。
2. **T11/Phase 15A 的验收是否真的会渲染 OCCT handle 的 GUI**：若 `--features occt` 只用于离线/后端测试而不接 GUI，P1 风险可降级到 Phase 15C；这取决于 T5/T10b2 的接线范围与用户验收口径，我无法从当前代码判定。
3. **测试 1 的 2% 体积容差是否为有意**（log 未解释为何选 2%）；我按“新测试、非放宽既有断言”处理，不据此打回。
4. **`dist_to_intersection` 未来是否会有依赖 999 哨兵的消费者**：目前没有；若后续 GUI/渲染引入“到交线距离”混合场，需要先统一两个后端的语义（解析=真实距离/999、OCCT=全 0）。
5. **GUI 错位是推断不是实测**：我没有在 `--features occt` 下启动 workbench GUI（当前仓库还没有该 feature 路径可跑），结论基于 `Viewport3D.tsx:213-224` 的解析代码路径与 OCCT 输出布局的直接对照。

---

**给 Lead 的最终结论：PASS。** 最关键的一条理由：T2m 的硬约束全部独立复现通过——只改 4 个文件且 `metrics.rs` 纯追加（485+/0−）、`cargo fmt`/`clippy -D warnings` 干净、`aether-kernel-occt` 57/57、workspace 235/235 全绿（既有 178 不受影响）、D9.1 六字段与 D9.2 八字段逐条读代码核对与测试断言一致、5 个新测试覆盖 brief 且无放宽/无 `#[ignore]`/无硬编码“刚好通过”值、`T2m.log` 在 commit 内且含 RED 原始输出与全部实测数字。唯一需要 Lead 动作的是 `edge_polylines` 跨后端布局这一**契约 D9.1 缺口**（实现无错）：请在 T5/T11 前把它定为单一布局（建议 stride-7），否则 `--features occt` 的 GUI 边线渲染会错。
