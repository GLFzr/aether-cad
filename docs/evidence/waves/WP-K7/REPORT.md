# WP-K7 报告 — 曲面图元（R21 的一半 / M12 的一半）

> 分支：`task/WP-K7`｜worktree：`.worktrees/WP-K7`｜私有 target：`G:/newcad/target/wt/WP-K7`
> 契约授权：Lead **D-033**（`crates/aether-contracts` 只增不改 + `T15.0b_contract.md` 文末追加 v3.5 附录）+ **D-034**（审查 P3-1 拍板：产品默认 OCCT 时球/锥/环必须出真 MANIFOLD B-Rep）。
> 提交链：`6455d85`（特性）→ `7fd20b1`（v3.5 附录）→ `9dda971`/`36b7681`（清理 + merge `c85be59`）→ `ac98450`/`d376094`（证据）→ `34861dd`（merge `ce63ed1`）→ **`ad79e1d`（审查修复 P3-1/P1-1/P1-2/P1-3）** → 最终 merge + 证据提交（见 §2 最终 tip）。
> 交付物：代码+测试提交、契约附录（v3.5 + v3.5.1 勘误）、`proven_red.json` + `proven_red_review_fixes.log`、Gate-S 用例草案 + `case_change_record.json`、独立审查 `REVIEW.md`、本报告。

## 1. 做了什么（逐条对应 §4.3 WP-K7 动作编号）

### 1.1 DSL/内核 `sphere(radius)`、`cone(r1,r2,height)`、`torus(major_r,minor_r)`（动作 1）
- **契约（只增不改，D-033）** `crates/aether-contracts/src/lib.rs`：
  - `GeometryKernelTrait` 增加 `sphere_solid(radius, center, tag)`、`cone_solid(r1, r2, height, center, axis, tag)`、`torus_solid(major_radius, minor_radius, center, axis, tag)`，**三个都带默认 `Err(Unsupported)` 实现**（D17：不能实现的后端必须拒绝，不许回面片替身）；
  - `ConstructiveOpKind` 增加 additive 变体 `SurfacePrimitive`（快照 `feature_name` 承载具体图元名）。
- **解析后端** `crates/aether-kernel/src/{brep,exact_brep,exact_tessellator,tessellator}.rs`：
  - cone（frustum）：精确 Dual-Domain B-Rep（`make_exact_cone`，V=2/E=3/F=3，`CONICAL_SURFACE` + 两个 `PLANE` 端盖，seam 是直线母线且 pcurve 的 v 方向 = `height/L`，保持 Three-Curve 一致）；
  - torus：精确 Dual-Domain B-Rep（`make_exact_torus`，V=1/E=2/F=1/L=1，genus 1，单 `TOROIDAL_SURFACE` 面，UV 环 = `[0,2π]²` 的 CCW 边界）；
  - sphere（纯解析构建的诚实降级）：两退化极点使本仓库的闭 2-流形校验无法接受"整个球一个面"的拓扑，故按 **面片体 + 精确闭式体积** 交付（**自适应 UV 网格**：按弦高上界 `R(1-cos θ/2) ≤ 0.05 mm` 选步长并加 0.09 rad 品质上限，逐三角形实测弦高 ≤ 0.05 mm；每纬度带面带"面内真实三角形的径向法向"；体积 `4/3πr³`、面积 `4πr²` 取所表示解析曲面的闭式，D17 标 degraded；旧固定 12×48 网格实测弦高 0.257–0.319 mm，审查 P1-2 已修）；
  - 尖锥（`r2=0`，纯解析构建的诚实降级）：同理以面片体交付（**自适应扇区数**：弦高上界同上，实测侧向弦高 ≤0.05 mm；质心 = `base + axis_unit*h/4`，审查 P1-1 已修，旧实现写死 +Z），体积 `πh r1²/3`、侧面积 `π r1 √(r1²+h²)` 闭式；
  - `make_exact_cone` 只建 frustum（`r2>0`，V=2/E=3/F=3）；原尖锥精确分支在面片尖锥交付后不可达，已按审查 P3-2 删除（`debug_assert` 前置条件）；
  - 两者体积都不是"面片散度积分近似"：cone/torus 走 `exact_tessellator` 的解析曲面 Gauss 曲面积分（实测与闭式 rel ~1e-15），球/尖锥体积取解析曲面闭式并标降级。
- **OCCT 后端** `crates/aether-kernel-occt/src/{primitives,lib}.rs`：`BRepPrimAPI_MakeSphere/MakeCone/MakeTorus`（cadrum `Solid::sphere/cone/torus`），先做参数校验再进 FFI（非法输入不能穿过 FFI 触发进程 abort），支持任意 `center`/`axis`（`rotate_from_z` + `translate`）。
- **路由** `crates/aether-kernel/src/auto_kernel.rs`：三方法 analytic-first；带 `INVALID_ARGUMENT` 标记的校验拒绝直接上抛、**不重试 OCCT**（与 WP-S7 同规则），其余后端失败才回落并记账。
- **DSL** `crates/aether-lang/src/evaluator.rs`：新增 `sphere` / `cone`（别名 `frustum`）/ `torus` 算子，参数 `radius/r1/r2/height/major_radius/minor_radius/center/axis`，走 `positive_dimension`/`non_negative_dimension` 校验，快照 `op_kind = SurfacePrimitive`。
- **审查修复（D-034，commit `ad79e1d`）**：P3-1 路由改为 OCCT-first（新 witness `occt_default_sphere_is_manifold`）；P1-1 尖锥质心按 axis（新 witness `cone_centroid_follows_axis`，+X/+Y/+Z/斜轴 vs OCCT 1e-6）；P1-2 球/尖锥面片按 0.05 mm 弦高自适应（新 witness `sphere_delivery_accuracy_claim_is_met`，实测交付三角形）；P1-3/P2-1 零轴统一为 `Err`（新 witness `zero_axis_is_error`，契约 v3.5.1 勘误）；P3-2 证据引用/Gate-S register id/死代码清理；P3-3 球面法向增加"交付三角形网格独立校验"。

### 1.2 导数/法向：面法向、曲率（G0–G2 通道可测）（动作 2）
- `AnalyticalSurface` 新增三个**解析闭式**通道（`brep.rs`）：
  - `normal_at(u,v)`：sphere = 径向；cone = `cos α·radial − sin α·axis`；torus = `cos v·radial + sin v·axis`；cylinder/plane 同式；`NurbsPatch` 返回 `None`（不编造）。
  - `gaussian_curvature_at(u,v)`：sphere `1/r²`；cone/cylinder/plane `0`；torus `cos v/(r(R+r cos v))`。
  - `principal_curvatures_at(u,v)`：sphere `[1/r,1/r]`；cone `[0, cos α/r(v)]`；torus `[cos v/(R+r cos v), 1/r]`。
- **面法向刷新**：通用精确 tessellator 对"整环"面用三角形叉积求和取平均，径向分量相消后留下轴向假法向（甚至不与曲面相切）。`make_cone_brep`/`make_torus_brep` 现在用面内一个真实顶点的解析法向刷新 `BRepFace.normal`，G1/渲染/法向选择器通道拿到的是真法向。
- G0 由体本身（watertight 精确 B-Rep / 解析曲面点距）钉住；G1 由法向；G2 由曲率通道；三者均在 `surface_primitives_normals_are_correct` 中以 1e-6（曲率 1e-9）实测。

### 1.3 非法参数 → Err（动作 3）
- `radius ≤ 0`/非有限、`center`/`axis` 非有限、`cone: r1 ≤ 0、r2 < 0、height ≤ 0`、`torus: R ≤ 0、r ≤ 0、r ≥ R（自交）`、`0/NaN` 一律 `Err` 且错误文本点名参数；解析侧加 `INVALID_ARGUMENT` 标记，`AutoKernel` 不重试。
- **零长度 `axis`（审查 P1-3/P2-1，契约 v3.5.1 勘误）**：`axis=[0,0,0]`/长度 `≤1e-12`/非有限一律 `Err`（两后端 + 产品路由），**不再**静默替换 +Z；trait 文档、D18.1 勘误行与实现三处一致（witness `zero_axis_is_error`）。
- DSL 侧 `sphere(radius=-10mm)` 等在求值器 `positive_dimension` 处即 Err（test: `dsl_rejects_illegal_surface_primitive_parameters`）。

### 1.4 STEP 导出（动作 4）
- 解析 cone（frustum）/torus：`write_step` 走解析 AP242 writer → `MANIFOLD_SOLID_BREP` + `ADVANCED_FACE` + `CONICAL_SURFACE`/`TOROIDAL_SURFACE`，`FILE_SCHEMA(('AP242…`，**无** `FACETED_BREP`；自解析往返体积与闭式 rel ≤1e-6（cone 实测 2.9e-9，torus 精确）。
- OCCT 后端：STEP 实体类同样是 `CONICAL_SURFACE`/`TOROIDAL_SURFACE`（schema 归 WP0.3/D01）。
- **产品默认构建（审查 P3-1/D-034 后）**：球/锥/环一律 OCCT 真 B-Rep——`MANIFOLD_SOLID_BREP` + `SPHERICAL_SURFACE`/`CONICAL_SURFACE`/`TOROIDAL_SURFACE`，`FACETED_BREP` 计数 0（witness `occt_default_sphere_is_manifold`）。
- **纯解析构建**（`--no-default-features`）：球/尖锥仍诚实为 `FACETED_BREP` + `degraded`，不冒充 MANIFOLD（D17；见 §5 not_covered）；其网格已按 0.05 mm 弦高自适应细分（P1-2）。

### 1.5 Gate-S 用例草案 + case_change_record（动作 5）
- 草案 `docs/evidence/waves/WP-K7/gate_s_cases/wp_k7_surface.json`（4 条：球体积+诚实表示、锥体积+AP242 CONICAL_SURFACE、环体积+AP242 TOROIDAL_SURFACE、非法半径拒绝）+ 探针模型 `docs/evidence/waves/WP-K7/models/*.aether`。
- `docs/evidence/waves/WP-K7/case_change_record.json`：声明 `files_modified_in_gate_s = []`、既有断言/容差零改动、草案待 Lead/gate-fix 安装。
- **未改 `tools/gate_s/**`**（红线 3）。

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `sphere_volume_matches_closed_form` 绿（两后端，rel 1e-6） | 解析：r∈{1,12.5,30,100} mm 体积对 `4/3πr³` 全部 rel=0（闭式），质心/包围盒 rel ≤1e-9；OCCT：体积 rel ≤1.3e-16，惯量对平行轴闭式 rel ≤1e-6；AutoKernel（产品默认）路由到 **OCCT**（审查 P3-1 后） | `cargo test -j 1 -p aether-kernel --features occt --test wp_k7_surface_primitives sphere_volume_matches_closed_form` → 1 passed | 通过 |
| 2 | `cone_torus_step_is_analytic` 绿（锥/环体积闭式；STEP 含曲面实体，不是 FACETED） | 解析锥 `πh(r1²+r1r2+r2²)/3` rel=7.1e-16、尖锥 `πh r1²/3` rel=0；环 `2π²Rr²` rel=2.2e-15。STEP：`MANIFOLD_SOLID_BREP`+`ADVANCED_FACE`+`CONICAL_SURFACE`/`TOROIDAL_SURFACE`+AP242，`FACETED_BREP` 计数 0；往返体积 rel 2.9e-9（锥）/0（环）。OCCT 侧同闭式 rel ≤1e-16 且 STEP 实体类相同 | `cargo test -j 1 -p aether-kernel --features occt --test wp_k7_surface_primitives cone_torus_step_is_analytic`；`cargo test -j 1 -p aether-kernel-occt --test wp_k7_surface_primitives occt_cone_torus_step_is_analytic` → 各 1 passed | 通过 |
| 3 | `surface_primitives_normals_are_correct` 绿（球=径向、锥=锥半角、环=解析，1e-6） | 12×3 球采样法向=径向 1e-6；锥 12×4 采样 `n·radial=cos α`、`n·axis=−sin α`（1e-6）且面法向 `horizontal=cos α`、`n_z=−sin α`（1e-9）；环 10×8 采样法向=解析式（1e-6）且面法向由面内真实顶点独立复算（1e-6）；G2：球 `K=1/r²`、锥 `K=0`、环 `K=cos v/(r(R+r cos v))` 与主曲率均 1e-9 | `cargo test -j 1 -p aether-kernel --features occt --test wp_k7_surface_primitives surface_primitives_normals_are_correct` → 1 passed | 通过 |
| 4 | 三条都有 proven-red（基线 master 上红） | 基线 `3e489d2`（未改 master 的独立 worktree `.worktrees/WP-K7-red`）上三个 witness 二进制**全部编译红 exit 101**：`E0599 no method sphere_solid/cone_solid/torus_solid`、`E0599 no variant SurfacePrimitive`（共 20+2+17 errors） | 见 `proven_red.json` + `docs/evidence/waves/WP-K7/proven_red_kernel.log` | 通过 |
| 5 | `cargo test -j 1 -p aether-kernel -p aether-kernel-occt --features occt` 全绿；既有测试一个不少 | **最终 tip `7e49e62`**（审查修复 + merge master `60db96a`；末提交仅证据/测试 lint 修复）：GATE OCCT 套件 exit 0，**254 passed / 0 failed**（47 suites）；新增 13 条测试全绿（kernel 8 + occt 3 + lang 2）。既有测试文件零修改、零删除（`git diff master...HEAD --name-status -- crates` 无 D、tests/ 只有 A） | `docs/evidence/waves/WP-K7/final_suite_review_fixed.log` | 通过 |
| 6 | 默认（非 occt feature）套件 + app 套件不回归 | 最终 tip `7e49e62`：`cargo test -j 1 -p aether-kernel -p aether-lang`（纯解析构建）**181 passed / 0 failed**（43 suites）；`cargo test -j 1 -p aether-app`（默认 occt 产品构建）**105 passed / 0 failed**（21 suites） | `docs/evidence/waves/WP-K7/final_suite_review_fixed.log` | 通过 |
| 7 | 格式 + 静态 | 最终 tip：`cargo fmt --all -- --check` exit 0；`cargo clippy -j 2 --workspace --all-targets -- -D warnings` exit 0 | `final_suite_review_fixed.log` | 通过 |
| 8 | 契约只增不改 | 契约改动 = 3 个带默认 `Err` 的 trait 方法 + 1 个 enum 变体；`T15.0b_contract.md` 仅文末追加 “Contract v3.5 附录”（+89 行，既有正文零改动，`git diff` 可见纯追加） | `git show 6455d85 -- crates/aether-contracts ; git show 7fd20b1 --stat` | 通过 |

**最终 tip**：`7e49e621b0f636babf46039efce8f890dae75285`（审查修复 + 证据提交；被测代码树 = merge `de6304b`，master `60db96a`），工作树干净、已 `git merge master`。

**fixed / resolved / not_covered（三个数）**：

| 数 | 值 | 说明 |
|---|---|---|
| **fixed** | **0** | 没有整条 register 条目被关闭：R21 与 M12 都只交付"曲面图元"半边，NURBS 半边仍在 WP-K8/K9。不把半条当整条（V3 §5.2-4）。 |
| **resolved** | **0** | 同上；本包不认领任何整条 S/A/M/R 条目为 resolved。 |
| **not_covered** | **2** | ① R21 的 NURBS 控制网输入半边（WP-K8/K9）；② M12 的 NURBS 输入/NURBS-NURBS 布尔/自由曲面件半边（WP-K8/K9 + 范围声明）。另附 2 条本包内的技术 not_covered：球/尖锥的精确 B-Rep 与解析 STEP（退化拓扑，当前以面片+闭式体积+D17 降级交付）；曲面-曲面解析布尔（超出本 WP，走既有 BSP/OCCT 路由，不声称解析精确）。 |

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

> 基线：`3e489d2`（未改动 master 的独立 worktree `.worktrees/WP-K7-red`，detached HEAD；测试文件原样拷入，不改产品代码）。日志：`docs/evidence/waves/WP-K7/proven_red_kernel.log`。

| 判据 | 基线 sha | 用例 | exit | 修复前输出摘要 |
|---|---|---|---|---|
| 1 sphrere 体积 | `3e489d2` | `sphere_volume_matches_closed_form` | 101 | `error[E0599]: no method named 'sphere_solid' found for struct 'HybridGeometryKernel'`（occt-gated 半边同样 `OcctKernel` 无该方法），20 errors |
| 2 锥/环体积+STEP | `3e489d2` | `cone_torus_step_is_analytic`（+ OCCT 同名） | 101 | `error[E0599]: no method named 'cone_solid'/'torus_solid'`；`OcctKernel` 17 errors；DSL 无算子、`CONICAL_SURFACE`/`TOROIDAL_SURFACE` 路径不可达 |
| 3 法向/曲率 | `3e489d2` | `surface_primitives_normals_are_correct` | 101 | 同上编译红：`AnalyticalSurface::normal_at/gaussian_curvature_at/principal_curvatures_at` 在基线不存在，三个图元也无法构造 |
| DSL 可达性（支撑） | `3e489d2` | `dsl_exposes_sphere_cone_torus` | 101 | `error[E0599]: no variant ... 'SurfacePrimitive' found for enum 'ConstructiveOpKind'`（2 errors） |

修复后：四个 witness 全绿（见 §2）。另有 `surface_primitives_reject_illegal_parameters`、`occt_*` 三条与 DSL 拒绝用例同时转绿。

### 3.1 审查修复的 proven-red（Lead 审查后追加，commit `ad79e1d`）

> 基线：`34861dd`（= 审查时的分支 tip，即修复前最后一棵代码树）。测试文件原样拷入独立 worktree 运行；日志 `docs/evidence/waves/WP-K7/proven_red_review_fixes.log`；详见 `proven_red.json` 的 `review_fixes` 段。

| 审查项 | 修复前 sha | 用例 | exit | 修复前输出摘要 |
|---|---|---|---|---|
| P3-1 产品默认路由 | `34861dd` | `occt_default_sphere_is_manifold` | 101 | `assertion left == right failed: the product-default router must build sphere on OCCT (P3-1)`（left: `Some(Analytic)`） |
| P1-1 尖锥质心 | `34861dd` | `cone_centroid_follows_axis` | 101 | `apex-cone centroid[0] for axis [1.0, 0.0, 0.0]: actual=1.0e1, expected=2.25e1`（应 12.5，实得 10.0——旧实现只加 Z） |
| P1-2 球面片精度 | `34861dd` | `sphere_delivery_accuracy_claim_is_met` | 101 | `sphere r=30: measured max chord deviation 0.319232 mm exceeds the declared 0.050 mm accuracy (D17 / A07)` |
| P1-3 零轴语义 | `34861dd` | `zero_axis_is_error` | 101 | `a zero/non-finite axis must be refused by the analytic cone: 1`（`axis=[0,0,0]` 仍返回 `Ok(1)`） |

修复后四条全绿；另 `surface_primitives_normals_are_correct` 增加了"交付三角形网格独立校验"（P3-3），`surface_primitives_reject_illegal_parameters`/OCCT 拒绝用例补了零轴覆盖。

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

### 4.1 文件（`git diff master...HEAD --stat`；产品代码 9 个 + 新测试 3 个 + 契约/证据）

| 文件 | 改动 |
|---|---|
| `crates/aether-contracts/src/lib.rs` | **additive**：3 个 trait 方法（默认 `Err`）+ `ConstructiveOpKind::SurfacePrimitive`；无既有定义/语义改动 |
| `crates/aether-kernel/src/brep.rs` | `AnalyticalSurface::{normal_at,gaussian_curvature_at,principal_curvatures_at}`；`make_sphere_brep`/`make_cone_brep`/`make_apex_cone_brep`/`make_torus_brep`/`refresh_surface_primitive_face_normals` |
| `crates/aether-kernel/src/exact_brep.rs` | `ExactManifoldSolidBRep::make_exact_cone`、`make_exact_torus`（+ 辅助） |
| `crates/aether-kernel/src/tessellator.rs` | `HybridGeometryKernel` 实现 3 个新 trait 方法（含参数校验与 `INVALID_ARGUMENT` 标记） |
| `crates/aether-kernel/src/auto_kernel.rs` | `AutoKernel` 三方法 analytic-first 路由 + 校验拒绝不重试 |
| `crates/aether-kernel-occt/src/primitives.rs` | `sphere_solid`/`cone_solid`/`torus_solid`（BRepPrimAPI + 前置校验） |
| `crates/aether-kernel-occt/src/lib.rs` | 两个 feature 形态（occt / 无 occt shell）都实现新方法；shell 形态返回 `BUILT_WITHOUT_OCCT` |
| `crates/aether-lang/src/evaluator.rs` | `sphere`/`cone`|`frustum`/`torus` 算子（+ `SurfacePrimitive` 快照类型） |
| `docs/evidence/T15.0b_contract.md` | **仅文末追加** Contract v3.5 附录 D18（+89 行；语义/参数域/法向曲率约定/STEP/测试映射/not_covered） |
| `crates/aether-kernel/tests/wp_k7_surface_primitives.rs` | 新（4 tests） |
| `crates/aether-kernel-occt/tests/wp_k7_surface_primitives.rs` | 新（3 tests） |
| `crates/aether-lang/tests/wp_k7_surface_dsl.rs` | 新（2 tests） |
| `docs/evidence/waves/WP-K7/**` | 新：REPORT、proven_red.json、proven_red_kernel.log、proven_red_review_fixes.log、final_suite_merged.log、test_name_ledger.txt、REVIEW.md、gate_s_cases/、models/、case_change_record.json |

### 4.2 既有测试/断言/容差
- **零改动**：没有修改、删除、跳过任何既有测试；没有放宽任何断言或容差（`git diff master...HEAD -- '*tests*'` 只出现三个新增测试文件）。
- 既有测试名一个不少：见 §2 #5 与 `test_name_ledger.txt`（added = 9，removed = 0）。

### 4.3 契约
- 触碰契约，但**严格限定在 Lead D-033 授权范围内**：`aether-contracts` additive（3 方法 + 1 变体）、`T15.0b_contract.md` 仅追加 v3.5 附录。无既有条款语义变更；无冲突需要上报。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **独立审查 `REVIEW.md` 的三条阻塞项与一条拍板项均已关闭**（commit `ad79e1d`，证据 `proven_red_review_fixes.log`）：
   - **P3-1（Lead 拍板 D-034）**：产品默认构建改 OCCT-first，球/锥/环出真 `MANIFOLD_SOLID_BREP`（witness `occt_default_sphere_is_manifold`）；面片球/尖锥只存在于纯解析构建。
   - **P1-1**：尖锥质心 `base + axis_unit*h/4`（witness `cone_centroid_follows_axis`，四轴 vs OCCT 1e-6）。
   - **P1-2**：球/尖锥面片按 0.05 mm 弦高自适应，实测交付三角形弦高 ≤0.05 mm 且 D17 accuracy 字段与之一致（witness `sphere_delivery_accuracy_claim_is_met`）。
   - **P1-3/P2-1**：零长度轴统一 `Err`（witness `zero_axis_is_error`），契约追加 v3.5.1 勘误 D18.1，trait 文档/附录/两后端实现三处一致。
   - P3-2 证据引用/未知 register id/死代码、P3-3 测试强度（球面法向与体积加独立网格校验）一并处理。
2. **not_covered（明确不声称）**：R21/M12 的 NURBS 半边（WP-K8/K9）；NURBS-NURBS 布尔；自由曲面件。两者都不在本 WP 的完成声明内。
3. **纯解析构建的球 / 尖锥仍是面片体**：两退化极点/尖点使本仓库闭 2-流形校验无法接受其"整面"精确拓扑，纯解析构建（`--no-default-features`）交付"面片体 + 解析曲面闭式体积 + D17 `degraded=true`"、STEP 为 `FACETED_BREP`（诚实，不冒充 MANIFOLD）。产品默认构建由 OCCT 出真 B-Rep（D-034），因此这只影响无 OCCT 的构建。若要纯解析构建也出 `SPHERICAL_SURFACE` 精确体，需先扩展 Dual-Domain 校验以接受退化边（属 WP-K9 容差体系范畴），本包不擅自改契约校验。
4. **Gate-S 草案未安装**：按红线 3 未改 `tools/gate_s/**`；4 条草案在 `docs/evidence/waves/WP-K7/gate_s_cases/`（`register_ids` 用真实 id `M12`；R21 只在正文引用——R21 在 `INDUSTRIAL_BAR.md` 而非 `register.json`），需 Lead/gate-fix 决定是否并入冻结基线（`case_change_record.json` 已声明零既有断言改动）。球用例期望已按 D-034 改为 `MANIFOLD` + `SPHERICAL_SURFACE` + AP242。
5. **OCCT `is_watertight` 假阴性**：OCCT 的 sew 单壳代理对整球/整环面返回 false（`metrics.rs` 既有 D6 已知假阴性，非本包引入）；体积/STEP/拓扑判据不受影响，但若未来有 Gate-S 断言要求 OCCT 球 `watertight=true`，需按 D6 口径处理（本包 Gate-S 草案的 `watertight` 断言因此只用于解析后端面片体，产品默认球的候选断言应改用 `representation/schema/step_contains`）。
6. **曲面-曲面解析布尔**：球/环面参与 `boolean_op` 时走既有 BSP/OCCT 路由，不声称解析精确（D18.6 已写明）。
