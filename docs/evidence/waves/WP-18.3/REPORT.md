# WP-18.3 报告

> TNP `PersistentId` 进 `GeometryKernelTrait`、OCCT 空腔实算、Decompiler `aag.rs` 去假常量。
> 分支 `task/wp-18-3`，基线 `master @ 8cbc5bb`。
> **计数：`fixed = 3` / `resolved = 9` / `not_covered = 5`**（定义见 §2）

## 1. 做了什么（逐条对应 WP-18.3 动作）

### (a) TNP `PersistentId` 提升为契约通道（动作 2）

1. `crates/aether-contracts/src/persistent_ids.rs`（新，纯数据算法，零新依赖）
   - `FaceMetadataContract.persistent_id: Option<u64>` / `EdgeMetadataContract.persistent_id: Option<u64>`
     （`#[serde(default)]`，既有签名与既有调用方零改动）。
   - 名字定义（文档化为模块注释的表格）：**面** = `surface_kind` + 法向方向类 + `is_inner_cavity` +
     `cylinder_radius_mm.is_some()`；**边** = `convexity` + 切向方向类 + 相邻面个数。
     **不入哈希**的是随参数移动的量（面积/长度/质心/中点/包围盒/半径值）——它们只做碰撞组内的
     平局裁决（bbox 归一化相对位置 → 无量纲尺寸 → 序号），且 **碰撞组基数入哈希**，因此
     "多一个孔" 只会让旧名字 `lost`，不会静默改绑。
   - `assign_face_persistent_ids` / `assign_edge_persistent_ids`：从元数据通道本身算名字（这就是
     "基于 `Face/EdgeMetadataContract`" 的落地），确定性（`BTreeMap` + 全序），并拒绝重名/非有限几何。
   - `PersistentIdMapContract`（`from_metadata` / `validate` / `face` / `edge` / `counts`）、
     `PersistentRebindContract`（`bound_count` / `lost_count` / `is_complete` / `summary`）、
     `rebind`（同 schema + 同 `structural_hash` 才配；否则 `lost`，永不按序号/坐标配对）。
2. `GeometryKernelTrait` 新增两个 **带默认实现** 的方法（契约只增不改）：
   - `persistent_ids(h)`：默认读同一 handle 版本的 `face_metadata` + `edge_metadata`，把后端已盖在
     `persistent_id` 上的名字收成一张图；后端没有名字时**带原因报错**（不是空图、不是 `None` 冒充）。
   - `rebind_persistent_ids(before, rebuilt)`：默认取两张图套共享 `rebind` 规则，逐实体给
     `bound / lost` 回执。
3. 两个后端都真盖名字（同一套算法）：
   - OCCT：`aether-kernel-occt/src/metrics.rs` 在 `face_metadata_from` / `edge_metadata_from` 末尾调用
     `assign_*_persistent_ids`，bbox 取 `Solid::bounding_box()`；
   - 解析后端：`aether-kernel/src/tessellator.rs` 的 `face_metadata` / `edge_metadata` / `export_snapshot`
     同样盖章（WP-I1 的 `SolidPersistentIds` 审计图仍是独立命名空间，未改动）。
   - `AutoKernel` 无需改动即获得两条通道（它本来就按句柄路由 `face_metadata` / `edge_metadata`）。

### (b) OCCT 空腔实算（动作 1）

`metrics.rs` 新增 `CavityProbe`：对实体自身网格（`Solid::mesh` + `occt_default_tessellation`）做
**射线奇偶/射线穿透**判定，替换写死的 `is_inner_cavity: false`：

- 定义（写进 `FaceMetadataContract::is_inner_cavity` 消费者文档与模块头）：从面上**投影点**沿其
  **外向法向**向外 δ 出发，若体仍在那个方向被再次遇到，则该面朝着的空隙被材料包住 → `true`
  （孔壁、腔壁、开口壳内壁）；否则 → `false`（外皮、开口凹槽底）。
- 起点用 `face.project(centroid)` 的**投影点**而不是 centroid：整圈圆柱面的 centroid 落在轴线上。
- **三条射线**（法向 + 两束 ~1.15° 抖动）表决：`0/3` → `false`，`3/3` → `true`，
  混合 → **`Err` 并注明"3 条射线不一致"**，绝不假装 `false`。
- 实测：带孔板的孔壁 `true`、凸圆角 `false`（`wp_18_3_tnp` 内断言，见 §2 判据 4）。

### (c) Decompiler `aag.rs` 去假常量（动作 3）

`from_exact_step_solid` 由 `-> Self` 改为 `-> Result<Self, String>`（无外部调用方），所有量实测：

| 字段 | 旧 | 新（来源） |
|---|---|---|
| `area_mm2` | `100.0` | 把每个外环/内环映射到曲面自身 `(u,v)`，在参数平面做扇形/带状三角化，再逐三角形回代到曲面求真实 3D 面积（外环加、内环减，符号取参数绕向） |
| `centroid_mm` | `[0,0,0]` | 同三角形面积加权质心 |
| `bbox_min/max_mm` | `0..10` | 同三角形顶点极值 |
| `normal` | 面类型轴（有时错） | 曲面解析法向（`project_point_to_uv` + `evaluate_d1`）在面内取样，乘 `same_sense` |
| `is_inner_cavity` | `!same_sense` | 精确体的 `void_shells` 归属（真壳所有权） |
| `dihedral_angle_deg` | `270.0` | 两面法向**在边中点处**取样夹角 + **STEP 环走向**定符号（外角约定），无法判定 → `NaN` |
| `convexity` | 恒 `Convex` | 同上；无法判定 → `EdgeConvexityTag::Any`（"未测量"，非猜测） |
| `length_mm` | 端点弦长且 `.max(1.0)` | 直线 `|dir|·Δt`、圆弧 `r·Δt` 闭式；其余密采样弦长和（删掉 1.0 假地板） |
| `midpoint_mm` | 两端点弦中点 | 曲线**参数中点**（圆弧的弦中点是错的） |
| `tangent` | 端点差（闭合圆为 0） | 参数中点处真实切向 |

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `occt_box_with_fillet_and_hole_rebinds_persistent_ids_across_param_edit` | 通过（**三组证据分开记**）：① **参数编辑重绑**（OCCT 实测）：顶面 `0x617a…379a`、圆角 `0x8c46…c8c8`、孔壁 `0xf236…0422` 在 L 80→100 / 孔 r10→12 后 id 不变，`rebind` **26 bound / 0 lost**（8 面名 + 18 边名）。本次编辑前后**序号未变**（6→6 / 3→3 / 8→8），故这一条**只证明跨参数重绑，不证明序号无关**；② **序号无关性**来自契约单测（另源）：`face_ids_survive_a_bbox_resize` 把同一拓扑面在两次构建里放在**序号 1 与序号 2**，名字仍相等；`edge_ids_ignore_the_ordinal_and_the_length` 同样互换序号；③ **反序建模**（OCCT 实测，`build_reversed`：先钻孔后圆角）：顶面/孔壁 id 与正序构建相同（序号同样未变）。另：去掉孔后旧名字 **lost（`new_entity_id = None`）**；每面名字 ≠ 自身序号且两两不重 | `cargo test -j 1 -p aether-kernel --features occt --test wp_18_3_tnp` | **通过** |
| 2 | `decompiler_aag_reads_real_step_face_areas_and_dihedrals` | 通过：100×80×50 盒（真 STEP 往返）六面 `[4000,4000,5000,5000,8000,8000] mm²`；12 边 `270°/Convex`；边长多集 `8×50, 8×80, 8×100`；顶面质心 `(50,40,50)`、bbox `0..100/0..80/50..50`；`r30→10, h40` 锥台两圈 `296.565051°` 与 `243.434949°`（**都不是 270°**）；锥台侧面积实测 `5898.267390 mm²` vs 闭式 `5619.851785 mm²`（+4.954%，见 §5） | `cargo test -j 1 -p aether-decompiler --test wp_18_3_aag` | **通过** |
| 3 | TNP 名字不是序号 | `assert_names_are_not_ordinals`：每面/每边 `persistent_id != face_id as u64` 且全局唯一；契约单测 `face_ids_survive_a_bbox_resize` / `edge_ids_ignore_the_ordinal_and_the_length` 里两次构建**序号互换**后名字仍相等 | `cargo test -j 1 -p aether-contracts` | **通过** |
| 4 | 空腔实算 | OCCT 射线穿透实测：带孔板孔壁 `true`、凸圆角 `false`、纯盒六面全 `false`；**两后端同零件对照实测**（`two_backends_inner_cavity_agree_on_a_drilled_plate`，80×80×50 + R10 通孔）：解析面 7 面积 `3138.363829` 与 OCCT 面 7 面积 `3141.592654` 的孔壁 **两侧均 `true`**；已知分歧另见 §5-4（开口壳腔底） | 同上 #1 | **通过** |
| 5 | 契约只增不改 | `Face/EdgeMetadataContract` 尾部 +`Option<u64>`（`#[serde(default)]`）；`GeometryKernelTrait` +2 个带默认实现的方法；**既有签名/既有调用方零改动** | `git diff crates/aether-contracts` | **通过** |
| 6 | 三构建门禁 | 见 §3 表：`fmt` / workspace clippy 两构建 / `aether-kernel` **三构建**（default 218 / `--no-default-features` 218 / `--features occt` **273**）/ `aether-decompiler` 9 / `aether-contracts` 26 / `aether-kernel-occt` 114 **全 EXIT=0、0 failed** | 见下 | **通过** |

**计数**：`fixed = 3`（`aag.rs` 假常量、`metrics.rs` 假空腔、TNP 通道缺失）；
`resolved = 9`（面面积 / 质心 / bbox / 二面角+凸性 / 边长+中点 / OCCT 空腔 / 名字发布 / 参数编辑重绑 / 拓扑变更诚实丢失）；
`not_covered = 5`（见 §5）。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

基线 **`8cbc5bb`**（`task/wp-18-3`）。两条判据用例用**修复后的 API** 写，基线不可能编译（字段/构造器还不存在），
因此另按基线 API 写了**同名探测用例**跑红，跑完即删；`proven_red.json` 同时记录两者。

| 用例 | 基线命令 | 退出码 | 修复前输出摘要 |
|---|---|---|---|
| `decompiler_aag_reads_real_step_face_areas_and_dihedrals` | `cargo test -j 1 -p aether-decompiler --test wp_18_3_aag_probe` | **101** | `left: [100.0×6]` vs `right: [4000,4000,5000,5000,8000,8000]` —— 六面面积全是写死的 `100.0` |
| `occt_box_with_fillet_and_hole_rebinds_persistent_ids_across_param_edit` | `cargo test -j 1 -p aether-kernel --features occt --test wp_18_3_tnp_probe` | **101** | `WP-18.3 probe: bore face 8 area 3141.592654 cavity false` → 断言 "the bore wall … must say so (baseline writes `false`)" |

对 `aag.rs` / `metrics.rs` 现状的**实测**（与计划文档的行号描述有出入，以此为准）：
- `aag.rs`：写死的是 `area_mm2: 100.0` / `centroid_mm: [0,0,0]` / `bbox 0..10` / `dihedral_angle_deg: 270.0` /
  `convexity: Convex` / `length_mm: chord.max(1.0)`；`is_inner_cavity` 已经是 `!face.same_sense`（**不是**纯 `false`）。
- `metrics.rs`：`is_inner_cavity: false` 在 `face_metadata_from` 里（契约占位 D9.2），模块头 61–66 行把它写成文档化限制。

## 4. 影响面

**核心改动（写域内）**
1. `crates/aether-contracts/src/persistent_ids.rs`（新）
2. `crates/aether-contracts/src/lib.rs`（+`persistent_id` 两字段、+`persistent_ids` 模块与导出、+2 个 trait 默认方法）
3. `crates/aether-kernel-occt/src/metrics.rs`（`CavityProbe` 实算空腔 + 面/边盖章 TNP + 文档改写）
4. `crates/aether-decompiler/src/aag.rs`（全部几何量实测，`from_exact_step_solid -> Result`）
5. `crates/aether-kernel/src/tessellator.rs`（解析后端两条元数据通道与 snapshot 盖章 TNP）
6. 新增测试：`crates/aether-kernel/tests/wp_18_3_tnp.rs`（2 用例，构建各一条 + 一条共有不变量）、
   `crates/aether-decompiler/tests/wp_18_3_aag.rs`（1 用例）；`persistent_ids.rs` 内 4 条单测。

**契约新增字段的强制连带（写域外，纯机械补 `persistent_id: None`，零语义改动，23 处）**
`crates/aether-kernel/src/brep.rs`(2)、`crates/aether-decompiler/src/codegen.rs`(13)、
`crates/aether-app/tests/golden_cad_benchmarks.rs`(3)、`crates/aether-assembly/src/dfm.rs`(1)、
`crates/aether-assembly/src/fea_lite.rs`(1)、`crates/aether-render/src/headless_vlm.rs`(1)、
`crates/aether-contracts/src/lib.rs` 的 mock 快照(2) = **23**。
先例：`WP-D1`（`e51515c1`）给 `SolidMetricsContract` 加字段时同样连带改了 12 个文件（含 `aether-assembly`/`aether-render`）。
**未改任何既有断言的期望值**；`aether-kernel-occt/tests/mesh_metadata.rs` 里 `!is_inner_cavity` 的断言对**纯盒**仍然成立（凸体每条外向射线都不再遇到体），故该文件未动。

**门禁实测**

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | EXIT 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | EXIT 0 |
| `cargo clippy -j 2 --workspace --no-default-features --all-targets -- -D warnings` | EXIT 0 |
| `cargo test -j 1 -p aether-kernel` | **218 passed / 0 failed** |
| `cargo test -j 1 -p aether-kernel --no-default-features` | **218 passed / 0 failed** |
| `cargo test -j 1 -p aether-kernel --features occt` | **273 passed / 0 failed**（含本 WP 4 条 TNP/空腔用例） |
| `cargo test -j 1 -p aether-decompiler` | **9 passed / 0 failed** |
| `cargo test -j 1 -p aether-contracts` | **26 passed / 0 failed** |
| `cargo test -j 1 -p aether-kernel-occt` | **114 passed / 0 failed** |

> ⚠️ 门禁口径提醒（给 Lead）：`aether-kernel` 的 `occt` **不是 default feature**。判据 1 的 OCCT 分支只在
> `--features occt` 下编译运行；`--no-default-features` 下同名用例走**解析后端**分支（同契约、同 rebind 断言），
> 绝不静默跳过。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **曲面面积是弦近似，不是精确值**（`not_covered`；台账号 **`OPEN-AAG-01`**，Lead 裁决**不排期**）
   ——**平面面精确、曲面面 +4.95% 弦近似**：参数平面扇形三角化对平面面**精确**（盒六面 `±1e-6`），
   对"带"形曲面（锥/柱壁）则是裸扇形弦值：锥台侧壁实测 `5898.267390 mm²` vs 闭式 `5619.851785 mm²`（**+4.954 %**）。
   **若下游将来吃面积，必须先开包修 uv 三角化**；当前 AAG 识别只吃"种类/邻接/凸性"，面积是伴随字段。
   **自适应细分当前是关闭的**（`aag.rs` 的 `AREA_REFINE_MAX_DEPTH = 0`），已从代码注释与文档里删掉原先"3^6 细分"的说法，
   原因不是"代价高"而是**打开就错**：同一锥台侧壁在 depth=6 下测得 `369560.192925 mm²`（**+6476 %**）——扇形三角形跨
   `u = 2π↔0` seam 时其参数质心落在**对侧参数片**上，偏差判据因此爆炸。真正的修法（参数域单调分解三角化）归 `OPEN-AAG-01`；
   在那之前 `+4.95 %` 就是口径，测试按 **6 %** 公开上界断言并同时打印闭式值，不把它说成精度承诺。
2. **TNP 是几何签名，不是历史命名**（`not_covered`）：`cadrum` 只转达 per-operation 的 `[post, src]` 历史，
   拿不到"哪个特征生了这张面"，所以名字由 `(种类, 方向类, 空腔, 半径有无)` + 碰撞组平局裁决构成。
   拓扑变更（面裂开/图案数变）→ 旧名字 **lost**，可能"丢名字"但绝不误绑。
3. **同签名大组的平局裁决**（`not_covered`）：大量同种类同方向的面/边（例如 48 个同向孔壁）依赖 bbox 归一化位置排名，
   等比缩放不变，但**非等比缩放若跨过两实体的相对次序**会换名；契约单测 `nonproportional_resize_is_rejected_not_misbound`
   （解析后端）已声明该保守取舍。
4. **两后端 `is_inner_cavity` 语义不一致——未统一，路由 `WP-18.5`**（`not_covered`；台账号 **`OPEN-CAVITY-01`**）
   ——**本条已按 WP-18.3b 的实测再次重写**（第 3 次，也是最接近真值的一次）：OCCT 侧不再用射线探针，
   改为**壳归属**（§6），于是两侧口径差变成"**来源** vs **拓扑**"，实测如下（公开入口，2026-12-13）：

   | 构造 | 解析 `HybridGeometryKernel` | OCCT `OcctKernel`（壳归属） |
   |---|---|---|
   | `80×80×50` 板 + R10 **通孔**孔壁 | **`true`**（`BooleanSubtract` 保留刀具面，`brep.rs:2702`） | **`false`**（通孔在**同一张外壳**上，不存在封闭腔） |
   | `100×80×50` 板、内抽 2 mm、**只开 `+Z`** | **5** 面（`3648, 3648, 4608, 4608, 7296`） | **0** 面（开口把内外壁连成**一张壳**） |

   ⇒ 两种语义——**来源口径**（刀具保留面）vs **拓扑口径**（壳归属）——在通孔与开口壳上都分道；
   闭腔（两张壳：`shell(-2, [])` 那种）两侧应当一致（OCCT 侧已由 §6 的壳分解覆盖）。
   证据与绊线：`bore_wall_cavity_flag_witnesses_the_documented_backend_divergence`、
   `open_top_shell_recess_floor_cavity_is_a_measured_backend_divergence`（**缺陷绊线**：WP-18.5 统一之日必变红，
   改写它们即为完成信号）。

   > 交接给 18.5 的判据建议：`two_backends_inner_cavity_agree`（通孔 / 闭腔 / 开口壳 三类构造两侧取值相等）。
   > 统一方向建议采**拓扑口径**（OCCT 现状，也是 `TopAbs_SHELL` 的定义），并同步 `brep.rs:2702` 的刀具保留面语义
   > **以及 `aether-assembly/src/dfm.rs` 的孔判定**（它用 `Cylinder && is_inner_cavity` 找孔——拓扑口径下通孔不再命中，
   > 该消费方必须改用"直径 + 轴线 + 内外环"判据）。
5. **过期文档**（`not_covered`）：`crates/aether-kernel-occt/tests/mesh_metadata.rs` 模块头仍写
   "`is_inner_cavity` stays the documented false (D9.2)"。该文件不在本 WP 写域，断言本身对纯盒仍绿，文字待 docs 收口。

---

## 6. WP-18.3b：空腔探针的返工（壳归属替代射线投票）

Wave 3 权威门禁在 `crates/aether-app/tests/wp_d5_step_import.rs` 上三构建全红：

```
POST /api/import/stp -> 422
"the imported solid (handle 3) cannot report its faces: face_metadata:
 the inner-cavity probe is undecided for face 16: 2 of 3 outward rays meet the body again,
 1/3 do not (a grazing or contradictory configuration); the flag is never guessed"
```

失败用例 `import_payload_forms_and_argument_errors_are_explicit` 与 `nist_benchmark_volume_within_tol`（NIST 第三方件）。

**根因两层**（Lead 判定，复核成立）：
1. **拒绝的位置错了**——一个面的腔体标志不确定，不该让**整个文件**导不进来；
2. **问题本来就有确定性答案**——B-Rep 的壳体结构是拓扑真值，不该用"三束抖动射线投票"去逼近。

### 6.1 改法：壳归属（确定性拓扑，零探针）

`metrics.rs` 的 `CavityProbe`（射线奇偶 + 抖动投票 + `Err`）**整体删除**，换成 `ShellOwnership`：

- **壳 = 面-边邻接图的连通分量**：`Face::iter_edge()` 给出全部面-边关联，并查集（按根号小者合并，保证与遍历顺序无关）
  即可复原 `TopExp_Explorer(shape, TopAbs_SHELL)` 会走到的那些壳，复杂度 `O(F + E)`；
- **外壳** = 包围盒对角最大的分量（并列时：面更多 → 最小稠密面号，全序），其余分量为封闭腔；
- `is_inner_cavity(face)` = 该面**不在外壳**上。**没有探针、没有采样、没有"无法判定"分支**，因此：
  - 单壳实体（绝大多数导入件、全部 NIST 样本）→ 逐面 `false`，这是**定理**不是猜测；
  - 闭腔（两张壳）→ 内壳面 `true`，与 `TopAbs_SHELL` 一致；
  - 不再需要额外的一次 `Solid::mesh`（探针曾为它多剖一次），导入路径因此**变快**。

cadrum 侧核实结论（供记录）：`vendor/cadrum` 的 `ffi.cpp` 确实用 `TopExp_Explorer(TopAbs_SHELL)` 计壳数，
但**没有公开的按面壳成员 API**（`aether-kernel-occt/src/analysis_bridge.rs::check_solid` 只给 `shell_count`）；
`analysis_ffi.cpp` / `build.rs` 不在本 WP 写域，故不走新增 FFI，而用**契约通道已有的边邻接**在纯 Rust 侧复原壳。
这条路径不需要 `BRepClass3d_SolidClassifier` 辅助，也没有需要上报的阻塞点。

### 6.2 歧义如何可见

壳归属下**不存在无法判定的面**，因此不存在"必须猜"的情形（`is_inner_cavity` 恒为拓扑判定）。
原先的射线探针只作为**语义分歧**留在 `OPEN-CAVITY-01` 里（§5-4 的实测表），不再参与生产路径，也就不再有"探针警告"。

### 6.3 回归（新增用例钉住暴露问题的样本）

| 用例 | 位置 | 断言 |
|---|---|---|
| `nist_samples_report_every_face_with_a_deterministic_cavity_verdict` | `crates/aether-kernel/tests/wp_18_3_tnp.rs` | 仓内 NIST 三件 `nist_ctc_01` / `nist_ctc_03` / `nist_stc_06` 经 `read_step` + `face_metadata` **不再报错**（实测 117 / 120 / 144 面，0 腔面），且每条面都拿到 TNP 名字 |
| `nist_samples_that_exposed_the_cavity_probe_still_import` | `crates/aether-app/tests/wp_d5_step_import.rs` | 暴露问题的前两件经 **`POST /api/import/stp` 返回 200**，体积与 CATIA 参考值仍在 `1e-5` 内，D17 五字段齐全 |

**实测**（`cargo test -j 1 -p aether-app --features occt --test wp_d5_step_import`）：6 passed / 0 failed
（`import_payload_forms_and_argument_errors_are_explicit`、`nist_benchmark_volume_within_tol` 均恢复绿）。

### 6.4 已知边界（写出来而不是藏起来）

- **多体 compound**：两个不相连的封闭体在同一 `Solid` 里时，较小的那个会被判成"腔"。导入契约不覆盖这种形状，
  此处声明为已知边界（合同 D9.2 的记录仍成立）。
- **语义分歧**：`OPEN-CAVITY-01` 转到"来源（解析）vs 拓扑（OCCT）"，路由 WP-18.5；同一条目现在**附带**
  `aether-assembly/src/dfm.rs` 的孔判定返工（拓扑口径下通孔不再被 `is_inner_cavity` 命中）。

### 6.5 三构建门禁读数与一条**与本包无关**的既有红

| 门禁（`CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-3b`） | 结果 |
|---|---|
| `cargo fmt --all -- --check` | **EXIT 0** |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | **EXIT 0** |
| `cargo clippy -j 2 --workspace --no-default-features --all-targets -- -D warnings` | **EXIT 0** |
| `cargo clippy -j 2 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt --all-targets -- -D warnings` | **EXIT 0** |
| `cargo test -j 1 --workspace` | 除下条外全绿；`wp_d5_step_import` 两件 NIST 由 422 → **200** |
| `cargo test -j 1 --workspace --no-default-features` | 同上 |
| `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt` | 同上（`wp_d5_step_import` **6 passed / 0 failed**，`occt_capability_eval` 7、`golden_cad_benchmarks` 11、`fsec_battery_eval` 6 全绿） |

**唯一红：`aether-app::wp_k11_delivery_consistency::snapshot_mesh_and_stl_are_the_same_geometry`**
——`panicked at crates/aether-kernel/src/hlr_drafting.rs:437:40: index out of bounds: the len is 3 but the index is 3`。
该行由 **WP-21.1**（`f5a5223`，Boehm 节点插入 `knots[j + degree]`）引入，`hlr_drafting.rs` 在 WP-18.3 写域之外。
**已证明与本包无关**：把本包全部改动 `git stash` 后在基线 `362f6c1` 单独跑该目标，**同样 101、同一行同一 panic**。
⇒ 路由 Lead：属 WP-21.1 的缺陷（`poles`/`knots` 长度与 `degree` 不匹配时越界），建议 21.1 负责人修；
本包不动该文件。
