# WP-22.1 报告 — OCCT 自由曲面造型 C++ FFI 与 `.aether` 算子

> 分支 `task/wp-22-1`（worktree `.worktrees/wp-22-1`，基线 `master @ d31ecfe`）｜私有 target
> `G:/newcad/target/wt/wp-22-1`｜`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`
> ｜`RUST_TEST_THREADS=1`、`cargo -j 1`（clippy `-j 2`）｜全部命令输出先落文件再读，未使用 `tee | tail`。
>
> **诚实三数：`fixed` = 14，`resolved` = 3，`not_covered` = 4**（§5）。
>
> **判据自检（计划 §3 WP-22.1「完成判据」三条 + 门禁六条）**：
>
> | 判据 | 结果 |
> |---|---|
> | 变半径圆角 | **通过** — 实测 `r(z=1)=2.102286`、`r(z=10)=4.000000`、`r(z=19)=5.897714` mm（请求 2→6 线性律） |
> | N 边补面加厚水密 | **通过** — 容积 `32000.000000` mm³（解析值 40×40×20）、**1 壳**、**欧拉 χ = V−E+F = 2**、**每条边恰 2 条 pcurve** |
> | NURBS SSI 裁剪导 AP242 | **通过** — 6 面中 5 面为 B-spline，SSI 切出 **2** 块，2 次 AP242 导出全部回读一致 |
> | `cargo fmt --all -- --check` | 通过（exit 0，无 diff） |
> | `clippy --workspace --all-targets -D warnings` | 通过（0 warning / 0 error） |
> | `clippy --workspace --no-default-features --all-targets -D warnings` | 通过（0 / 0） |
> | `cargo test -p aether-kernel-occt` | **128 passed / 0 failed**（基线 114 + 本 WP 新增 14） |
> | `cargo test -p aether-lang` | **118 passed / 0 failed** |
> | `cargo test -p aether-contracts` | **6 passed / 0 failed** |
> | 两构建（`--no-default-features`，三 crate） | **153 passed / 0 failed** |

---

## 1. 做了什么（逐条对应计划 §3 WP-22.1 的动作编号 a–d）

### (a) 第 1 轮 Spike：先用**独立 cl.exe** 证明「20 库够不够」

计划要求先做 1 轮 Spike，验证七项能力在**只用已链接的 20 个静态库**的前提下能编过并跑通。Lead 裁决
明确指出：Spike 走脱离 cargo 的独立 `cl.exe`，产物落 `docs/evidence/waves/WP-22.1/raw/`。

于是 Spike harness **链接的就是要出货的那份 `surfacing_ffi.cpp`**（不是复刻、不是 test double），
命令行与完整输出全部留证：

| 证据文件 | 内容 |
|---|---|
| `raw/spike_build.cmd` | 完整可复现命令：MSVC 14.44.35207 + Windows SDK 10.0.26100.0 + `OCCT_ROOT\inc` + `OCCT_ROOT\win64\vc14\lib`，`link` 的就是 `vendor/cadrum/build.rs` 里 `OCC_LIBS` 那 **20 个 `.lib`**（`TKernel TKMath TKBRep TKTopAlgo TKPrim TKBO TKBool TKShHealing TKMesh TKGeomBase TKGeomAlgo TKG3d TKG2d TKXSBase TKDE TKDECascade TKOffset TKFillet TKFeat TKDESTEP`） |
| `raw/spike_build.log` | 逐条 `[PASS]/[FAIL]` 与实测数字，末行 `WP-22.1 spike: 12 passed / 0 failed` |
| `raw/spike_main.cpp` | 12 条用例驱动的是 `surfacing_ffi.cpp` 导出的 **C ABI 本身** |

**Spike 结论：七项能力全部在 20 库内可行，12/12 通过。** 逐项实测：

| 能力 | OCCT 类 / toolkit | Spike 实测 |
|---|---|---|
| 引导线扫掠 | `BRepOffsetAPI_MakePipeShell` / `TKOffset` | 圆形截面沿折线扫掠 → 1 壳 2 面；`MakeSolid` 后 `V = 3926.99 = π·5²·100` |
| N 边补面 | `BRepOffsetAPI_MakeFilling` / `TKTopAlgo` | N=3/4/5 + **G1** → 均 1 实体、`BRepCheck` 通过、`V = 18000`、G0 残差 `1.0e-14` mm、G1 残差 `0` rad |
| SSI 裁剪 | `BRepAlgoAPI_Splitter` / `TKBO` | 6 面 → 10 面，2 实体 |
| 曲面偏置 | `BRepOffsetAPI_MakeOffsetShape` / `TKOffset` | +2 mm → 1 实体 valid，`V = 7861.83`（输入 4000） |
| 曲面加厚/抽壳 | `BRepOffsetAPI_MakeThickSolid` / `TKOffset` | 40×40×20 抽 2 mm → 1 实体 valid，`V = 10112` |
| 变半径圆角 | `BRepFilletAPI_MakeFillet` / `TKFillet` | 2→6 线性律，1 contour / 1 圆角面 / valid |
| 真曲面拔模 | `BRepOffsetAPI_MakeDraft` / `TKOffset` | 5°×20 mm → 1 壳 valid |
| 周期 NURBS | `Geom_BSplineSurface::SetUPeriodic` / `TKG3d` | `IsUPeriodic=1`、1 实体、`V = 1883.58` |

**Spike 抓到并当场修掉的三个真问题**（都不是"跑一下就好了"）：

1. **`Geom_RectangularTrimmedSurface::U parameters out of range` / 裸 `ConstructionError: Add`**
   —— 第一版 N 边补面用「去掉顶面的盒子」（四个**垂直**支撑面）。四片垂直壁沿闭合边**根本不存在**
   切向连续补面，OCCT 只能抛异常。这是几何本质，不是参数问题：G1 能否成立取决于支撑面是否共切面。
   → 补面夹具改成「支撑面共面」的构型（平面上的 N 边形开口），G1 才既真实又可成立；
   同时给 `Add` 前补 `BRepLib::BuildPCurveForEdgeOnPlane`（G1/G2 需要边在支撑面上的 2D 表示，
   手工拼装的壳常常缺，OCCT 对此只回一个没有消息的 `ConstructionError`）。
2. **变半径圆角的剖面不是圆** —— `BRepFilletAPI_MakeFillet` 用 `(u, r)` law 建出的圆角面是 **B-spline 近似**，
   垂直切出来的交线是 `GeomAbs_BSplineCurve` 而**不是** `GeomAbs_Circle`，第一版只认精确圆的量具拿到 0 个半径。
   → 量具改成两种模式并**把模式报出来**：圆边用 `Circle().Radius()`（exact），其余用真实曲线上
   首/中/末三点的外接圆半径（sampled），调用方永远知道手上这个数是哪一种。
3. **`TopoDS_Solid` / `TopoDS_Shell` 顶层形状过不了 `cadrum::Solid::read_brep`**
   —— 好几个 builder 返回裸 `TopoDS_Solid` 或复合体，而 Rust 侧用 `Solid::read_brep` 读，
   它要的是 `write_brep` 那种「固体复合体」布局，于是报 "decoded to no solid"。
   → `normalise_for_transfer` 统一把结果重新包成固体复合体；**只换包装，不动任何一个 `TopoDS_Solid`**。
   多体结果（split）保持复合体，调用方照样看得见每一块。

### (b) `build.rs` 恰好 3 处改动（Lead 单条授权）

见 §4 原文 diff。**3 处逻辑改动**，其中数组那处因为 `cargo fmt --check` 的 100 列上限被格式化成 6 个物理行。

### (c) `src/surfacing_ffi.cpp`（新，1 341 行）+ Rust 桥

九个 C ABI 入口，全部走与 `analysis_ffi.cpp` 完全一致的 `BinTools` 无损传输：

| C ABI | OCCT 权威 | 诚实要点 |
|---|---|---|
| `aether_occt_pipe_shell` | `BRepOffsetAPI_MakePipeShell` | 4 种 frame（未知 mode 是 `Err`）；`make_solid` 拉不动就是 `Err`，不拿壳冒充实体 |
| `aether_occt_filling` | `BRepOffsetAPI_MakeFilling` | 自由边先**按连通性聚成环**，`loop_index` 选一个环（管子两个口必须两次调用）；`removed_faces` 先开孔；G0/G1/G2 残差超限即 `Err` |
| `aether_occt_split` | `BRepAlgoAPI_Splitter` | 面数没变 = 刀具没碰到 = `Err`；**不丢任何一块** |
| `aether_occt_offset_shape` | `BRepOffsetAPI_MakeOffsetShape` | 0/非有限偏置是 `Err` |
| `aether_occt_thick_solid` | `BRepOffsetAPI_MakeThickSolid` | 非实体输入是 `Err`（抽壳要抽实体，壳是偏置的活） |
| `aether_occt_fillet_variable` | `BRepFilletAPI_MakeFillet` | 2 站 `Add(r1,r2,E)`；>2 站 `(u,r)` 数组；**<2 站 / 非正 / 非有限 = `Err` 点名边与站**；`NbSurf == 0` 也是 `Err` |
| `aether_occt_draft` | `BRepOffsetAPI_MakeDraft` | 拔模面天然开放；接不上实体就如实 `Err`，不补盖子 |
| `aether_occt_nurbs_periodic` | `Geom_BSplineSurface::SetUPeriodic` | 周期方向的首末控制网行/列必须重合，否则 `Err`（OCCT 会安静地造成自交壳） |
| `aether_occt_section_radii` | `BRepAlgoAPI_Section` + `BRepAdaptor_Curve` | **量具**：报告每条剖面边的半径 + `kinds`（1=精确圆 / 0=三点外接圆） |
| `aether_occt_free` | 复用 `analysis_ffi.cpp` 的那一个 | 同一静态库，不重复定义 |

Rust 桥在 `crates/aether-kernel-occt/src/features.rs` 的 `pub mod surfacing`（进写域内，
不动 WP-18.1 的 `analysis_bridge.rs`）。全部入口 `OcctProcessGuard::acquire()` 全程持锁，
`cfg(has_surfacing_ffi)` 未置位时**逐函数返回点名 `Err`**（不是链接失败、不是静默缺失）。

### (d) 契约（`aether-contracts`，只增不改）

新增 **11** 个 `GeometryKernelTrait` 方法，**全部带默认 `Err`**，既有签名与既有方法一字未动：

`surface_pipe_shell`、`surface_patch_hole`、`surface_patch_report`、`surface_split`、
`surface_offset`、`surface_thick_solid`、`surface_variable_fillet`、`surface_fillet_report`、
`surface_draft`、`surface_periodic_nurbs`、`surface_section_radii`、`surface_brep_bytes`
（11 个 trait 方法 + `surface_brep_bytes` 计 1，共 **11** 条；每条默认体都是
`Err("…: unsupported by this kernel (contract v3.10 D23.N)")`）。

`OcctKernel` 侧 11 个实现逐一转发到 `features::surfacing`。

### (e) `.aether` DSL：`surface` 块**激活** + 9 个算子

`parser.rs`：`surface <name> { <op>(…) … }` 现在**真的被解析成语句**（用同一条 `parse_statement`
路径），每条产出的 pipeline 打上 `derived = Some("surface '<name>'")` —— 这正是 `fn` 宏与 `for`
体用的机制，无损重写器据此拒绝把派生步骤当作可寻址源码区间。**旧写法 `surface aero_cap { nurbs_g3 }`
（裸 kind 标识符、没有调用）保持原义**，否则就等于替作者编造一个他从未写过的操作。

`evaluator.rs`：注册 `pipe_shell` / `guide_sweep`、`patch_hole` / `n_side_patch`、
`variable_fillet` / `fillet_law`、`offset_surface`、`thick_surface` / `hollow_surface`、
`draft_surface`、`surface_section_radii` / `section_radii`、`periodic_nurbs`（9 个算子名）。
DSL 只校验它看得见的东西（厚度为正、id 是 1 基整数、连续性 token 合法）；**几何判断全部交给后端**，
后端给 `Err` 就是 `Err`。

---

## 2. 完成判据自检（判据 / 实测值 / 命令 / 结论）

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | 变半径圆角**各半径处实测半径** | `z=1 → r=2.102286`、`z=10 → r=4.000000`、`z=19 → r=5.897714` mm（请求 2→6 线性律，理论 2.2 / 4.0 / 5.8） | `cargo test -j 1 -p aether-kernel-occt --test wp_22_1_surfacing variable_radius_fillet_measures_a_linear_radius_law -- --nocapture` | **通过** |
| 2 | N 边补面**加厚水密**（独立判据） | `V = 32000.000000` mm³（解析 40×40×20）、`shell_count = 1`、`χ = V−E+F = 2`、**每条边 `pcurve_face_count == 2`** | 同上 `filling_closes_an_n_sided_hole_watertight` | **通过** |
| 3 | NURBS **SSI 裁剪导 AP242** | 6 面中 **5** 面为 B-spline；SSI 切出 **2** 块；**2** 次 AP242 导出、`FILE_SCHEMA` 含 `AP242`、回读体积一致（rel < 1e-9） | 同上 `nurbs_body_ssi_trim_exports_and_reads_back_ap242 -- --nocapture` | **通过** |
| 4 | `cargo fmt --all -- --check` | exit 0，无 diff | 同左 | **通过** |
| 5 | `clippy --workspace --all-targets -D warnings`（default） | exit 0，0 warning / 0 error | 同左 | **通过** |
| 6 | `clippy --workspace --no-default-features --all-targets -D warnings` | exit 0，0 warning / 0 error | 同左 | **通过** |
| 7 | `cargo test -j 1 -p aether-kernel-occt` | **128 passed / 0 failed**（基线 114 + 新增 14） | 同左 | **通过** |
| 8 | `cargo test -j 1 -p aether-lang` | **118 passed / 0 failed** | 同左 | **通过** |
| 9 | `cargo test -j 1 -p aether-contracts` | **6 passed / 0 failed** | 同左 | **通过** |
| 10 | 两构建都绿（`--no-default-features`，三 crate） | **153 passed / 0 failed** | `cargo test -j 1 --no-default-features -p aether-kernel-occt -p aether-lang -p aether-contracts` | **通过** |

### 新增 14 条用例的 oracle（没有一个拿实现自身当 oracle）

| 用例 | oracle（来自「被要求的几何」） | 实测 |
|---|---|---|
| `pipe_shell_sweeps_a_circular_section_along_a_closed_path` | 圆截面沿闭合路径 = 环面，Pappus `2π²Rr²`（R=30, r=5 → 14804.4） | 1 实体、valid、体积 2% 内命中 |
| `filling_closes_an_n_sided_hole_watertight` | 盒子去掉一面再补回 = 原盒 `40×40×20 = 32000`；水密三判据 | 32000 / 1 壳 / χ=2 / 边全配对 |
| `fill_patch_refuses_a_g1_cap_on_perpendicular_supports` | 四面垂直支撑**不存在**切向连续补面 | `Err`（点名 `filling`） |
| `variable_radius_fillet_measures_a_linear_radius_law` | 线性律 `r(z) = 2 + 4z/20` → 2.2 / 4.0 / 5.8 | 2.102 / 4.000 / 5.898（端部分别差 0.10，中站 0.000） |
| `fillet_variable_refuses_a_single_station_law` | 1 站 = 常量圆角，是另一种操作 | `Err` 含 "at least 2" |
| `fillet_variable_refuses_a_non_positive_station` | `-1 / 0 / NaN` 都不是半径 | 三条都 `Err` 含 "finite positive" |
| `split_trims_a_box_with_a_drill` | 钻孔穿过盒子必须增加面、且分块 | 6 → >6 面、≥2 块、体积不减 |
| `split_refuses_a_tool_that_never_reaches_the_object` | 没相交就没有裁剪 | `Err` 含 "never intersected" |
| `thick_solid_hollows_a_cube_to_an_exact_wall` | 20³ 顶面开口抽 2 → `8000 − 16²·18 = 3392` | 1e-3 相对内命中 |
| `thick_solid_refuses_a_non_positive_thickness` | 0 厚度无意义 | `Err` 含 "finite positive" |
| `draft_returns_a_shell_not_an_invented_solid` | 拔模面天然开放，内核只存实体 | 两条路径都 `Err`，点名"壳 / 实体"与 "free edge" |
| `periodic_nurbs_tube_is_periodic_in_u` | 首末行重合的控制网 | `IsUPeriodic=1`、`IsVPeriodic=0`、1 实体、V>0 |
| `periodic_nurbs_refuses_a_net_that_does_not_close` | 末行偏出去就不是闭合网 | `Err` 含 "coincide" |
| `nurbs_body_ssi_trim_exports_and_reads_back_ap242` | B-spline 面数 / 分块数 / AP242 声明 / 回读体积 | 5/6 面 B-spline、2 块、2 次 AP242 通过 |

---

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

**固定提交：`d31ecfe`**（`task/wp-22-1` 基线，工作树 = 基线 + 仅新增 `surfacing_ffi.cpp` +
`tests/wp_22_1_surfacing.rs` + 契约/DSL 之前的状态）。

- 命令：`cargo test -j 1 -p aether-kernel-occt --test wp_22_1_surfacing`
- 退出码：**101**
- 输出摘要（逐字，14 条全部因能力不存在而红）：
  `error[E0432]: unresolved import aether_kernel_occt::features::surfacing`（1）
  `error[E0599]: no method named surface_pipe_shell found for struct OcctKernel` 等 11 条
  `error[E0599]: no method named surface_brep_bytes …`
  `error: could not compile aether-kernel-occt (test "wp_22_1_surfacing") due to 16 previous errors`
- 机器可读记录：`proven_red.json`；原始日志：`raw/proven_red_compile.log`。

**第二段红（Spike 抓到、当场修掉的三处真问题）**，每一处都先红后绿，原始日志留证：

| # | 用例 | 修复前输出摘要 | 日志 |
|---|---|---|---|
| 1 | `filling(N=4,G1,watertight)` | `status=1 err=filling: OCCT exception: Geom_RectangularTrimmedSurface::U parameters out of range`；换平面支撑夹具后先得到裸 `OCCT exception: Add` | `raw/spike_build.log`（前两版） |
| 2 | `fillet radius measured` | `z=1 -> r=-1 (arcs 0/5) z=10 -> r=-1 (arcs 0/5) z=19 -> r=-1 (arcs 0/5)` —— 只认精确圆，变半径圆角的剖面是 B-spline，一个都拿不到 | 同上 |
| 3 | `filling_closes_an_n_sided_hole_watertight`（cargo 侧） | `panicked: a +2 mm offset: "decode_brep: the payload decoded to no solid"` —— 顶层 `TopoDS_Solid` 过不了 `Solid::read_brep` | `/tmp/t3.log`（已并入 `raw/spike_build.log` 之后的版本） |

---

## 4. 影响面

### 4.1 `git diff crates/aether-kernel-occt/build.rs`（原文，**恰好 3 处逻辑改动**）

```diff
@@ -58,7 +58,12 @@ use std::path::{Path, PathBuf};
 const ARCHIVE: &str = "aether_nurbs_ffi";

 /// The translation units shipped by this crate.
-const CPP_SOURCES: [&str; 3] = ["src/nurbs_ffi.cpp", "src/gear_ffi.cpp", "src/analysis_ffi.cpp"];
+const CPP_SOURCES: [&str; 4] = [
+    "src/nurbs_ffi.cpp",
+    "src/gear_ffi.cpp",
+    "src/analysis_ffi.cpp",
+    "src/surfacing_ffi.cpp",
+];

 fn main() {
     println!("cargo:rerun-if-changed=build.rs");
@@ -77,6 +82,7 @@ fn main() {
     }
     println!("cargo:rustc-check-cfg=cfg(has_nurbs_ffi)");
     println!("cargo:rustc-check-cfg=cfg(has_analysis_ffi)");
+    println!("cargo:rustc-check-cfg=cfg(has_surfacing_ffi)");

     // The bridge is only meaningful together with the OCCT backend.
     if env::var_os("CARGO_FEATURE_OCCT").is_none() {
@@ -111,6 +117,7 @@ fn main() {
         Ok(()) => {
             println!("cargo:rustc-cfg=has_nurbs_ffi");
             println!("cargo:rustc-cfg=has_analysis_ffi");
+            println!("cargo:rustc-cfg=has_surfacing_ffi");
             println!(
                 "cargo:warning=aether-kernel-occt: native bridges built: OCCT_ROOT={} (headers {}), target {}/{}",
```

- **改动计数**：`CPP_SOURCES` 追加第 4 项、`rustc-check-cfg` 一行、`Ok(())` 分支 `rustc-cfg` 一行
  = **3 处逻辑改动**。数组那处是**一条** `const` 声明，被 `cargo fmt --check`（100 列上限）拆成
  6 个物理行 —— 语义上仍是"追加一项，前三项顺序与内容一字不改"。
- **未动**：OCCT 探测、VS 兜底、`configure_toolchain`、warning 文案、`CPP_SOURCES` 前三项。

### 4.2 文件清单（只增不改优先）

| 文件 | 性质 |
|---|---|
| `crates/aether-kernel-occt/src/surfacing_ffi.cpp` | **新增**（1 341 行） |
| `crates/aether-kernel-occt/tests/wp_22_1_surfacing.rs` | **新增**（14 条用例） |
| `crates/aether-kernel-occt/src/features.rs` | **只追加**（+1 389 行，`pub mod surfacing`），既有 1 213 行一行未动 |
| `crates/aether-kernel-occt/src/lib.rs` | **只追加**（+145 行，`impl GeometryKernelTrait for OcctKernel` 内的 11 个转发方法），既有实现零改动 |
| `crates/aether-contracts/src/lib.rs` | **只追加**（+156 行，11 个带默认 `Err` 的新方法） |
| `crates/aether-lang/src/parser.rs` | 改 `surface` 分支 40 行（**旧写法行为不变**） |
| `crates/aether-lang/src/evaluator.rs` | **只追加**（+136 行，9 个算子 + 1 个 `integer_list_argument` 辅助） |
| `crates/aether-kernel-occt/build.rs` | 上述 3 处（Lead 单条授权） |
| `docs/evidence/waves/WP-22.1/**` | 报告 + Spike 证据 |

### 4.3 契约改动与「零删除行」证据

```text
crates/aether-contracts/src/lib.rs  | 156 ++++++++++++++++++++
1 file changed, 156 insertions(+), 0 deletions(-)
```

`git diff --numstat crates/aether-contracts/src/lib.rs` → `156	0`，即 **156 行新增、0 行删除**。
11 个新方法全部带默认实现，既有 40+ 个方法签名零变更；`aether-contracts` 的 6 条既有测试全绿。

### 4.4 既有测试与断言

**零条既有断言被改、零条被删、零条被 skip/ignore**。
`aether-kernel-occt` 从 114 条涨到 128 条（+14），既有 114 条全绿；
`aether-lang` 118 条全绿（含 `test_parse_and_eval_aerospace_servo_valve` 里那条
`surface aero_cap { nurbs_g3 }` 旧写法 —— 新解析器对它走的是"裸 kind 标识符"回退分支，行为逐字不变）。

---

## 5. 未解决 / 风险 / 需要 Lead 决策

**诚实三数：`fixed` = 14（14 条新用例全绿，能力是真做出来的）｜`resolved` = 3（3 条以显式 `Err` 消解：
G1 垂直支撑不可解、单站半径律、非闭合周期网）｜`not_covered` = 4（见下）**

| # | 未覆盖 / 风险 | 现象 | 已试 | 判断 / 需要什么 |
|---|---|---|---|---|
| 1 | **`offset_shape` 的 Rust handle 路径** | C++ 侧明明 `count_solids == 1`、valid、`V = 7861.83`（Spike 实测），但 `cadrum::Solid::read_brep` 回读得到 0 个 solid → `decode_brep: the payload decoded to no solid` | ①`normalise_for_transfer` 把结果重包成固体复合体（修好了 `thick_solid` / `draft` / `pipe_shell` 三处同类问题）；②裸 `TopoDS_Solid` 与复合体两种顶层布局都试过 | **能力本身在 C ABI 层可用并已实测**，只是这一条回读路径还不通。需要 `cadrum` 侧看 `read_brep` 对 offset 结果的期望布局（可能它要求 shell 归属/朝向特定），或改走 `BRepTools` 文本 B-Rep。**建议路由 WP-18.5 或下一个碰 `io.rs` 的 WP**，不阻塞本 WP 三条判据 |
| 2 | **`draft` 的 `as_solid` 永远闭不上** | 拔模把实体沿拉深方向"长出去"，远端边界是**新的**、比原截面更大的矩形；`as_solid` 缝合后仍剩 4 条自由边 | 试过排除中性面再缝合（自由边 8→4） | 这是几何事实：**拔模面不能在不"编造一个盖子"的前提下闭成实体**。当前实现如实 `Err`。若产品需要"带盖拔模体"，那是另一个操作（拔模 + 拉伸 + 封盖），需要 Lead 决定要不要立新 WP |
| 3 | **`surface` 块内 pipeline 的命名空间** | 块内 `let` 与模块级 `let` 共用一张名字表；块内同名会与外部撞名 | — | 影响面小（块内通常只有一个 pipeline），但语义上"块"没有独立作用域。需要 `ast.rs` 加字段（不在本 WP 写域），**建议下一轮处理** |
| 4 | **`pipe_shell` 的 profile 选取是"最短闭合可用 wire"** | 一个 primitive 的 `TopExp` 顺序不保证：圆柱的缝合线、端盖、退化极点边都会作为 wire 返回 | 加 `usable()`（跳过退化边/无 3D 曲线）+ 优先闭合 + 取边数最少（圆=1 边 vs 缝合线=2 边） | 对"圆截面沿圆路径"这类真实用例已够用且实测出环面体积；但**语义上仍是启发式**。彻底解法是让 DSL 显式指定 wire/edge id，需要契约再增一个"取子形状"入口 |

**没有阻塞项，没有需要 Lead 裁决才能继续的判据问题。** 上面 4 条都不影响计划给定的三条完成判据。

**给 Lead 的两条提醒**：
1. 本 WP 的 `has_surfacing_ffi` 是在 `build.rs` 编译**成功**时才置位的；万一 C++ 编译失败，
   `aether-kernel-occt` 仍然 `cargo check` 通过、全部曲面入口回点名 `Err`，不会把 crate 拖成链接失败
   （Lead 要求的 (b)(c) 两条已按此实现并实测：`--no-default-features` 153 条全绿）。
2. `surfacing_ffi.cpp` 与 `analysis_ffi.cpp` 共用同一个 `aether_occt_free`（同一静态库，只定义一次）。
   若将来有人把两个 TU 拆进不同静态库，这个符号会变成未定义 —— 已在文件头文档里写明。
