# WP-18.1 报告 — OCCT 跨平台 FFI 编译基建与 `BinTools` 检查桥

> 分支 `task/wp-18-1`（worktree `.worktrees/wp-18-1`，基线 `master @ 36b5091`）｜私有 target
> `G:/newcad/target/wt/wp-18-1`｜`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`
> ｜`RUST_TEST_THREADS=1`、`cargo -j 1`（clippy `-j 2`）｜全部命令输出先落文件再读，未使用 `tee | tail`。
>
> 判据自检：`fmt` 0 / `clippy -D warnings` 0 / `cargo test -p aether-kernel-occt` **114 passed 0 failed**
> （= 基线 98 + WP-18.4 已合入 master 的 4 条 `aether-kernel-occt` lib 单测 + 本 WP 新增 12 条；
> rebase 到当前 master 前同一命令为 110 = 98 + 12，见 §2 #3 说明）
> / `wp_i8_gear` 5 passed 0 failed。**第 4 条判据为「部分」**——Windows 实跑通过，Linux 未在本机执行
> （无 Linux OCCT 归档，见 §2 与 §5 #1，已路由 WP-25.1 CI）。
>
> 诚实三数：**`fixed` = 7，`resolved` = 10，`not_covered` = 7**（§4 / §5）。

---

## 1. 做了什么（逐条对应计划 §3 WP-18.1 的动作编号 a–e）

### (a) Proven-Red 先行 —— 未改实现时先跑红

新建 `crates/aether-kernel-occt/tests/analysis_bridge.rs`（9 条验收用例，覆盖 5 个 FFI 入口 + 传输/拒绝路径），
在**未改任何实现**的基线 `36b5091` 上执行
`cargo test -j 1 -p aether-kernel-occt --test analysis_bridge` → **exit 101，12 条编译错误**：
`E0432 unresolved import aether_kernel_occt::analysis_bridge`、
`E0599 no method named occt_section_slice / occt_surface_props / occt_min_distance / occt_check_solid /
occt_extract_brep_data / occt_brep_bytes`。逐条用例记录见 `proven_red.json`，原始日志
`raw/proven_red_compile.log`。基线当时的桥状态（`has_nurbs_ffi` **已被** `vswhere` 找到的 MSVC 点亮，
即本次红是"能力不存在"而不是"工具链坏"）也一并写入 `proven_red.json.environment`。

同时采集了**改动前**的两组基线，供 §2/§4 对照：
`aether-kernel-occt` 套件 98 passed / 0 failed（19 个测试二进制，`raw/baseline_aether_kernel_occt.log`）；
`wp_i8_gear` 5 passed / 0 failed（`raw/baseline_wp_i8_gear.log`）。

### (b) `cc` 化 `build.rs` + `Cargo.toml` 增 `[build-dependencies] cc = "1"`

`crates/aether-kernel-occt/build.rs` 全量重写（363 → 464 行，+402 / −301），`Cargo.toml` 加 `[build-dependencies] cc = "1"`。

- **统一驱动三个翻译单元**（`nurbs_ffi.cpp` / `gear_ffi.cpp` / **新增 `analysis_ffi.cpp`**）进同一个静态库
  `aether_nurbs_ffi`，经 `cc::Build::try_compile` 构建；成功才 `cargo:rustc-cfg=has_nurbs_ffi` 与
  `=has_analysis_ffi`，失败则 `cargo:warning` + 把整段编译器诊断写进 `OUT_DIR/native_bridge.compile.log`
  （`cc` 的 `ToolExecError` 本身只显示命令行，这条落盘是唯一能看到真实诊断的地方）。
- **移除全部"只认 Windows/MSVC/x86_64"的早退**：原 `build.rs:200-220` 对 `target_os != windows`、
  `target_env != msvc`、`target_arch != x86_64` 三种情况直接 `return`，这是 Linux 上桥根本不存在、进而
  `wp_i8_gear.rs:28` 必须 `windows` 的根本原因。现在三种目标都放行，支持 Windows MSVC / Windows GNU(MinGW)
  / Linux GCC/Clang，32/64 位与 aarch64 均可（C ABI 与架构无关）。
- **MSVC 旗标与原手工脚本等价**：`/utf-8`、`/EHsc`、`/O2`、`-D_USE_MATH_DEFINES`、`-DNDEBUG`、
  `-D_USE_STD_VECTOR_ALGORITHMS=0`（最后一条是 `cadrum` 记录的消费者工具链地板，必须保留），
  `static_crt(false)` → `/MD`，与 OCCT 预编译包的 `…_MD` 一致（`cc` 在 MSVC 上恒发 `/MD`，不会发 `/MDd`）。
  GCC/Clang 侧用 `-fexceptions -O2` + 同名宏。
- **头文件目录兼容两种布局**：`$ROOT/include/opencascade`（Unix 布局）→ `$ROOT/inc`（本仓库布局）→ `$ROOT/include`，
  以目录内存在 `*.hxx` 为准，不是靠路径字符串猜。库目录兼容 `lib/` 与 `win64/*/lib`。
- **`OCCT_ROOT` 缺省探测**：`OCCT_ROOT` → `AETHER_OCCT_ROOT` → `$CARGO_TARGET_DIR/occt-*` →
  workspace 及其 **两级祖先** 的 `target/occt-*`（并各向下钻一层，因为本仓库布局是
  `target/occt-prebuilt/occt-8_0_1_…`），同分取字典序最新。**实测**：把 `OCCT_ROOT` 指向不存在的路径
  （`G:\does-not-exist\no-occt-here`）后仍然从 worktree 经祖先探测到
  `G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-…` 并成功编译桥（构建日志可见该 root）。
- **VS2022 标准安装路径兜底（绕开受限 shell 里 `vswhere` 返回 `[]`）**：先看 `AETHER_MSVC_TOOLS_DIR`；
  否则扫 `%ProgramFiles%` 与 `%ProgramFiles(x86)%` 下
  `Microsoft Visual Studio/<year>/<edition>/VC/Tools/MSVC/<version>`，年份与版本都取最新，找到 `cl.exe` 后
  把 `INCLUDE` / `LIB` / `PATH` 一并通过 `cc::Build::env` 交给编译器（Developer Command Prompt 里那套环境）。
  **实测本机日志**：`Visual Studio toolset 14.44.35207 taken from the standard install path
  (…\2022\BuildTools\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\cl.exe)`——这条路径完全不经过
  `vswhere`／COM setup（`cc` 自带的发现顺序是 COM → `vswhere`，本脚本改成先走标准路径）。
- **不重复发 OCCT 链接旗标**：20 个 `-l` 与 `rustc-link-search` 仍由 `vendor/cadrum/build.rs` 提供，
  本脚本只发 `rustc-link-lib=static=aether_nurbs_ffi`，避免静态库顺序被打乱。

### (c) FFI 前持有 `OcctProcessGuard::acquire()`

按动作编号点名的两处（基线行号 `nurbs.rs:362`、`gear.rs:454`）分别落在
`kernel_nurbs_patch` 与 `kernel_involute_gear_solid`，并**同时**覆盖同一路径的其余入口与真正的 FFI 站点，
使"跨 STEP 传输 + C++ 调用"整段都在同一把进程锁内（该锁按线程可重入，嵌在 `with_solid` 里安全）：

| 文件 | 位置 |
|---|---|
| `nurbs.rs` | `kernel_nurbs_patch`（基线 362 行）、`kernel_nurbs_surface_solid`、FFI 站点 `build_through_occt` |
| `gear.rs` | `kernel_involute_gear_solid`（基线 454 行）、`kernel_helical_solid`、`kernel_metric_thread_solid`、FFI 站点 `build_through_bridge` |

未加锁前这些路径里的 `cadrum::Solid::read_step`（STEP 回读）本身也是 OCCT 调用，同样在多线程下有
`0xc0000005` 风险，因此守卫加在**入口**而不是只加在 `extern "C"` 那一行。

### (d) 新增 `src/analysis_ffi.cpp`（809 行）+ `src/analysis_bridge.rs`（997 行）

**只调已链接的 20 个库**（`TKBRep` / `TKTopAlgo` / `TKBO` / `TKGeomBase` / `TKMath` / `TKernel` 承载的类），
**不碰 `TKHLR` / `TKDEIGES`**。传参走 `cadrum::Solid::write_brep`（= `BinTools::Write`）→ C++ 侧
`BinTools::Read`（先拷进 `std::istringstream`，因为该读取器会向后 seek 解析共享子形状），测的永远是**真
`TopoDS_Shape`**。

| C ABI | OCCT 权威 | 返回 |
|---|---|---|
| `aether_occt_section_slice` | `BRepAlgoAPI_Section` + `BRepGProp::LinearProperties` | 精确剖面总线长、非退化交线边数、每条边 11 点采样折线 |
| `aether_occt_surface_props` | `BRepLProp_SLProps`（order 2） | 点 / 单位法向 / 高斯 / 平均 / 最大 / 最小主曲率 / 两个主方向 / 点局部连续性 / 支撑曲面连续性 |
| `aether_occt_dist_shapes` | `BRepExtrema_DistShapeShape` | 最小距离、两侧最近点、最近点对数 |
| `aether_occt_check_solid` | `BRepCheck_Analyzer::IsValid` + 壳数 + `BRep_Tool::Tolerance` | 有效位、失效层名、solid/shell/face/edge/vertex 计数、容差 min/max |
| `aether_occt_extract_brep_data` | `BRepAdaptor_Surface/Curve` + `BRep_Tool::CurveOnSurface` + `BRepTools::OuterWire` | 面级解析/B-Spline 分类 + 次数 + rational + UV 界 + 支撑面连续性；每条 3D 边的曲线类型/次数/rational/长度；每条**面环边**的 2D pcurve 类型、反向标志、面内连续性；内外环（`outer` 位） |
| `aether_occt_free` | — | 释放上述所有 `malloc` 缓冲 |

Rust 侧 `analysis_bridge` 另给 `encode_brep` / `decode_brep`（`BinTools` 往返）与 6 个 `OcctKernel` 方法
（`occt_brep_bytes`、`occt_section_slice`、`occt_surface_props`、`occt_min_distance`、`occt_check_solid`、
`occt_extract_brep_data`），供 WP-18.2 直接路由 `section_cut` / `surface_analysis` /
`min_distance_subshapes` / `extract_drafting_brep` 与导入校验。

**OCCT 8.0.1 的三处 API 变更（实测撞上并已按新 API 重写，不是猜测）**
1. `BRepLProp_SLProps` 已变成模板别名 `GeomLProp_SLPropsBase<BRepAdaptor_Surface>`，构造收 **face adaptor**
   而不是 `Handle(Geom_Surface)`；主方向只能从 `CurvatureDirections(MaxD, MinD)` 取，`MaxDirection()` /
   `MinDirection()` 已不存在。
2. `BRepCheck_Analyzer` 不再有 `Status(shape)`，且 `ValidSub` 是 **private**。失效层名改为对
   shell/face/edge/vertex 逐类重跑 `IsValid` 推导（只在已判失效的路径上跑）。
3. `BRep_Tool::Continuity(E, F, Shape)` 已移除，只余 `(E, F1, F2)`。面内边连续性改用
   `BRep_Tool::MaxContinuity(edge)`（语义已写入代码注释与本报告 §5）。

**曲率符号（FIX-A，按面 `TopAbs_Orientation` 归一）**：`BRepLProp_SLProps` 的原始曲率是相对**支撑曲面参数法向**
取号的（`r=5` 外法向圆柱原始值 `kmax=0 / kmin=-0.2 / H=-0.1`）。产品口径改为「实体视角」：
报告的 [`normal`] 是**背离材料**的那一个（`TopAbs_REVERSED` 时取反），曲率用工程号（**凸为正、腔为负**），
即相对材料内向法向取号，故 `FORWARD` 取反、`REVERSED` 保持——旋转朝向即翻转符号，**没有任何「内壁」特例分支**。
`kmax/kmin` 成对乘号后重新排序（同时交换两个主方向）以保持 `max >= min`；`K` 因两个号同时翻转而不变。
未定义曲率仍回 `NaN`，**没有**为凑正号把 `NaN` 改成 `0.0`。

**诚实口径**：C++ 侧失败一律非零码 + `err` 缓冲，**不写**任何 out 参数；`BinTools::Read` 读不动的载荷
（`b""` / `b"\x00\x01\x02\x03"` / `b"not-a-brep-payload"`）返回 `Err`（有专门用例守住）；
曲率在 OCCT 报告"未定义"时回 **`NaN`**（调用方必须 `is_finite`），不伪造 `0.0` 让人读成"平的"。

### (e) 解除 `crates/aether-kernel/tests/wp_i8_gear.rs:28` 的 `windows` cfg

`#![cfg(all(feature = "occt", windows))]` → `#![cfg(feature = "occt")]`，注释同步改成"跨平台桥后
Windows/Linux 都能实跑"。该文件 **5 条用例与全部断言一字未动**。

---

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| # | 判据（计划 §3 WP-18.1「完成判据」+ 派单 §5） | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | 格式 | exit 0，无 diff 输出 | `cargo fmt --all -- --check` | **通过** |
| 2 | 静态检查（`-D warnings`） | exit 0，0 warning / 0 error | `cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings` | **通过** |
| 3 | `tests/` 新增 ≥5 条 OCCT FFI 单测全绿 | **12 passed / 0 failed / 0 ignored**（新二进制 `analysis_bridge`）；crate 合计 **114 passed / 0 failed / 0 ignored**（20 个二进制；基线 98 / 19）。合计构成：98 基线 + **4 条 `aether-kernel-occt` lib 单测来自已合入 master 的 WP-18.4**（该 crate 与 WP-18.4 共享，lib 单测二进制 14 → 18）+ 12 条本 WP 新增；rebase 到当前 master 之前同一命令为 110（= 98 + 12） | `cargo test -j 1 -p aether-kernel-occt` | **通过**（12 ≥ 5） |
| 4 | 解除 `windows` 限制后 `wp_i8_gear` 实跑 | **5 passed / 0 failed**（Windows；无 ignore、无 skip） | `cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear` | **部分：Windows 实跑通过 / Linux 未在本机执行**（本机无 Linux OCCT 归档与交叉工具链）。CI 待跑的确切两条命令：<br>`cargo test -j 1 -p aether-kernel-occt`<br>`cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear`<br>→ §5 #1，已路由 **WP-25.1 CI** |

**附加自检（不属于四条判据，但属于本 WP 自己的主张，一并实测）**

| 项 | 实测值 | 命令 | 结论 |
|---|---|---|---|
| 无 `occt` feature 仍可编译（`build.rs` 早退路径 + 文档化降级） | exit 0 | `cargo build -j 1 -p aether-kernel-occt --no-default-features` | 通过 |
| `occt` 开、桥缺（`not(has_analysis_ffi)`）分支也能过 `-D warnings` | exit 0 | 临时探针强制走该分支后 `cargo clippy … -D warnings`（探针在提交前已删除，见 §5 `not_covered` #6） | 通过 |
| `OCCT_ROOT` 缺省探测真的能找到 OCCT | 命令把 `OCCT_ROOT` 指向不存在路径，仍探测到 `G:\newcad\target\occt-prebuilt\occt-8_0_1_…` 并点亮桥 | `OCCT_ROOT='G:\does-not-exist\no-occt-here' cargo build -j 1 -p aether-kernel-occt` | 通过 |
| VS2022 标准路径兜底真的被用到 | 日志：`Visual Studio toolset 14.44.35207 taken from the standard install path (…BuildTools…)` | 同上构建 | 通过 |

**新增 12 条用例的 oracle 与实测**（都不拿实现自身当 oracle）：

| 用例 | oracle（来自"被要求的几何"，不是桥） | 实测 |
|---|---|---|
| `section_slice_of_box_is_the_ten_by_twenty_rectangle` | 10×20×30 盒在 `z=15` 剖切 → 矩形周长 `2*(10+20)=60`、4 条边 | 60.000000000、4 条边，采样点 z 全在 15.0 上，x/y 跨度 10/20 |
| `section_slice_refuses_a_degenerate_cutting_plane` | 零长法向/NaN 原点无法定义平面 | 两种输入都 `Err`，消息含 `normal` / `origin` |
| `surface_props_on_cylinder_flank_is_parabolic` | `r=5` **凸**圆柱侧面，产品号（凸为正）：`kmax=+0.2`、`kmin=0`、`H=+0.1`、`K=0`，且 `H=(kmax+kmin)/2`、`K=kmax*kmin` 恒成立 | 点半径 5、z=5；法向单位且背离轴；`kmax=0.2`、`kmin≈0`、`H=0.1`、`K≈0`；两条恒等式成立；轴向主方向对应 `kmin`（(0,0,±1)），圆周向对应 `kmax` |
| `curvature_sign_follows_the_face_orientation`（FIX-A 新增） | 同一 `r=5` 圆柱以**相反** `TopAbs_Orientation` 出现两次（实心外壁 FORWARD / 通孔壁 REVERSED）：\|k\| 必须相等而符号必须相反——符号只可能来自朝向 | 外壁 `kmax=+0.2 / kmin=0 / H=+0.1`；孔壁 `kmax=0 / kmin=-0.2 / H=-0.1`；两侧 `\|k\|` 一致（rel ≤1e-9）；`H`/`K` 恒等式在两种朝向下都成立；外壁法向背离轴、孔壁法向指入孔 |
| `surface_props_at_a_singular_point_refuses_instead_of_a_fake_number`（本轮新增） | 锥顶是支撑曲面的奇异点（`D1u = 0` ⇒ 无法向 ⇒ 无曲率）：必须 `Err`，**不许** `Ok{0.0}` 也**不许** `Ok{NaN}`；同一面的规则参数必须照常给出有限曲率 | 锥面 `v ∈ [0, 11.180339887498949]`（斜高 `5√5`）：`v = 11.1803…`（锥顶）→ `Err`（消息含 `normal`）；`v = 0`（底圆）与 `v` 中点 → `Ok` 且两主曲率均有限；恰好一端被拒（`refused.len() == 1`）；错误串含 `surface_props` |
| `surface_props_just_below_a_cone_apex_reports_nan_curvature`（本轮新增） | 锥面顶点下 `1e-9` 参数处：法向仍定义（`|D1u × D1v| ≈ 4.5e-10` 非零）但 `|D1u|² < theLinTol²`（`theLinTol = Precision::Confusion() = 1e-7`）⇒ OCCT 判曲率未定义：必须回 `NaN`（四元组全 `NaN`）、`point_continuity = G1`、**不许**是 `0.0`、不 panic | `v_max = 11.180339887498949`，取 `v = v_max − 1e-9` → **kmax=NaN、kmin=NaN、H=NaN、K=NaN**（逐项 `is_nan()` 正向断言 + 逐项 `!= 0.0`），`point_continuity = G1`，`\|normal\| = 1`，两个主方向全 `NaN`；同一面 `v = v_max − 1e-5`（带外）→ `kmax = 200000.00000482908`（半径 `5e-6`，`1/r` 相符）⇒ `NaN` 是**点**的属性不是面的 |
| `min_distance_between_two_boxes_is_the_gap` | 两个 10 mm 盒沿 +x 相距 20 → 距离恰 10，最近点在两面 `x=10` / `x=20` | 10.000000000，两侧最近点 x 分别 10 / 20，两点间距离 10；自身对自身 = 0 |
| `check_solid_accepts_a_true_box` | `BRepPrimAPI` 盒：valid、1 solid/1 shell/6 face/12 edge/8 vertex、容差 > 0 且极小 | 全部成立，`max_tolerance < 1e-3` |
| `extract_brep_data_describes_box_faces_edges_and_pcurves` | 盒 = 6 个平面 + 12 条直线边 + 每面 1 条外环 4 边 + 每条面环边有 2D pcurve | 全部成立，24 条面环边 pcurve 均非 `None` |
| `analysis_bridge_refuses_a_garbage_brep_payload` | 读不动的载荷必须 `Err`，不许"valid / distance 0" | 3 种垃圾载荷全部 `Err` 且消息非空 |
| `brep_round_trip_through_the_bridge_is_lossless` | 10×20×30 盒体积 6000，往返后 6 面/12 边/体积不变 | 6000.000000000，往返后 6 面 12 边，体积一致（rel ≤ 1e-9） |
| `extract_brep_data_reports_a_bspline_surface_for_a_nurbs_body` | NURBS 桥建的 `Geom_BSplineSurface` 必须被分类成 `BSpline`，次数 1×1、非 rational | 全部成立 |

---

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

固定提交：**`36b5091`**（`task/wp-18-1` 基线，工作树 = 基线 + 仅新增测试文件）。

- 命令：`cargo test -j 1 -p aether-kernel-occt --test analysis_bridge`
- 退出码：**101**，`error: could not compile aether-kernel-occt (test "analysis_bridge") due to 12 previous errors`
- 用例清单（9 条，全部因能力不存在而红）：`section_slice_of_box_is_the_ten_by_twenty_rectangle`、
  `section_slice_refuses_a_degenerate_cutting_plane`、`surface_props_on_cylinder_flank_is_parabolic`、
  `min_distance_between_two_boxes_is_the_gap`、`check_solid_accepts_a_true_box`、
  `extract_brep_data_describes_box_faces_edges_and_pcurves`、
  `analysis_bridge_refuses_a_garbage_brep_payload`、`brep_round_trip_through_the_bridge_is_lossless`、
  `extract_brep_data_reports_a_bspline_surface_for_a_nurbs_body`
- 输出摘要（逐字）：
  `error[E0432]: unresolved import aether_kernel_occt::analysis_bridge`（1）
  `error[E0599]: no method named occt_section_slice found for struct OcctKernel`（3）
  `error[E0599]: no method named occt_surface_props …`（1）
  `error[E0599]: no method named occt_min_distance …`（2）
  `error[E0599]: no method named occt_check_solid …`（1）
  `error[E0599]: no method named occt_extract_brep_data …`（3）
  `error[E0599]: no method named occt_brep_bytes …`（1）
- 机器可读记录：`proven_red.json`；原始日志：`raw/proven_red_compile.log`。

**第二段红（FIX-A 曲率符号，Lead 裁决后追加）**：`curvature_sign_follows_the_face_orientation` 是
FIX-A 落地后新增的用例，因此它的"修复前"是首个提交 **`4c1af1c`** 的 `analysis_ffi.cpp`（曲率仍按支撑曲面
参数法向取号）。把该文件从 git 原样取回、跑这条用例：

- 命令：`cargo test -j 1 -p aether-kernel-occt --test analysis_bridge curvature_sign_follows_the_face_orientation`
- 退出码：**101**
- 输出摘要：`the convex wall and the cavity wall have the same |curvature| at radius 5:
  actual=0.00000000000000000e0, expected=2.00000000000000011e-1, relative=2.000e-1 > 1.0e-9`
  —— 旧口径下凸壁报 `k_max=0.0 / k_min=-0.2`，产品口径要求的 `+0.2` 不存在，符号也不随朝向变化。
- 机器可读记录：`proven_red.json.fix_a_red` + `curvature_convention`（新旧四元组对照）；
  原始日志：`raw/proven_red_fix_a_orientation.log`。

**必须说清楚的一点**：`wp_i8_gear.rs:28` 的 `windows` cfg 在本机**不是**一条红——基线在 Windows 上
`5 passed / 0 failed`（`raw/baseline_wp_i8_gear.log`）。它是"平台范围放宽"而不是"修复已观测失败"，
`proven_red.json.additional_pre_change_measurements` 里如实记了这一条，避免把 (e) 说成修 bug。

---

## 4. 影响面（改动文件 / 既有测试与断言 / 契约）与诚实三数

> **`fixed` = 7｜`resolved` = 10｜`not_covered` = 7**。
> `fixed` = §4.0 列出的 7 条**既有缺陷**被消除；`resolved` = §4.4 表里 **10 条在本机实测通过**的验收项/主张；
> `not_covered` = §5 表里 **7 条未覆盖或未在本机验证**的项（含 Linux 实跑，按 FIX-D 计入）。
>
> **订正记录**：上一版 §5 #8 曾把「法向有、曲率无」的 `NaN` 分支写成**不可达**，并据此计入
> `not_covered`。复审用实测否掉了该论断（见 §4.4 第 10 行）：该分支**可达**，`NaN` 语义如实；
> 故改判 `resolved`，`not_covered` 由 8 回到 7、`resolved` 由 9 升到 10。

### 4.0 `fixed`（7 条既有缺陷）

| # | 缺陷 | 证据 |
|---|---|---|
| 1 | `build.rs` 对 `target_os != windows` 早退 → Linux/非 Windows 的桥根本不存在 | 基线 `build.rs:200-220`；改动后 §2 #4 |
| 2 | `build.rs` 依赖 `vswhere`/COM 发现 MSVC，受限 shell 下返回 `[]` 即丢工具链 | 新增标准安装路径探测，日志实测生效（§2 附加自检 #4） |
| 3 | `build.rs` 只认 `inc/` 一种头文件布局 | 现兼容 `include/opencascade` / `inc` / `include`，按内容校验 |
| 4 | `build.rs` 必须显式给 `OCCT_ROOT`，否则静默编出无桥二进制 | 现 `target/occt-*` 缺省探测实测生效（§2 附加自检 #3） |
| 5 | `nurbs.rs` FFI/STEP 传输路径未持 `OcctProcessGuard` | §1 (c) 表 |
| 6 | `gear.rs` FFI/STEP 传输路径未持 `OcctProcessGuard` | §1 (c) 表 |
| 7 | `wp_i8_gear.rs` 被 `windows` cfg 锁死，非 Windows 无法实跑 | §1 (e)；§2 #4 |

### 4.1 改动文件（11 个，全部在白名单内）

| 文件 | 性质 | 说明 |
|---|---|---|
| `crates/aether-kernel-occt/build.rs` | 重写 | `cc` 化 + 跨平台 + OCCT/VS 探测兜底 |
| `crates/aether-kernel-occt/Cargo.toml` | +7 行 | `[build-dependencies] cc = "1"` |
| `crates/aether-kernel-occt/src/analysis_ffi.cpp` | **新增** | 5 个 C ABI 入口 + `aether_occt_free` |
| `crates/aether-kernel-occt/src/analysis_bridge.rs` | **新增** | 类型/解析/5 个 Rust 入口 + `BinTools` 往返 |
| `crates/aether-kernel-occt/src/lib.rs` | +86 行 | `pub mod analysis_bridge` + 6 个 `OcctKernel::occt_*` |
| `crates/aether-kernel-occt/src/nurbs.rs` | +8 行 | 守卫 ×3 |
| `crates/aether-kernel-occt/src/gear.rs` | +10 行 | 守卫 ×4 |
| `crates/aether-kernel-occt/tests/analysis_bridge.rs` | **新增** | 9 条验收用例 |
| `crates/aether-kernel/tests/wp_i8_gear.rs` | 2 行 | 仅 `windows` cfg + 注释 |
| `docs/evidence/waves/WP-18.1/{REPORT.md,proven_red.json,raw/*}` | **新增** | 四件套 |
| `Cargo.lock` | **+1 行** | 见 4.2 |

未触碰：`aether-contracts`、其它 crate、`apps/workbench-ui`、`vendor/cadrum/**`、`tools/gate_s/**`、
`Cargo.lock` 之外的任何锁/清单文件。未新增除 `cc` 外的依赖；未新增 npm 包。

### 4.2 `Cargo.lock`：恰好 +1 行，无新增包、无版本变动（Lead 已裁决放行）

`git diff Cargo.lock` **原文**（这就是全部改动，逐字贴出）：

```diff
diff --git a/Cargo.lock b/Cargo.lock
index c1f07c3..3fab258 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -85,6 +85,7 @@ version = "0.1.0"
 dependencies = [
  "aether-contracts",
  "cadrum",
+ "cc",
 ]
```

说明：**`cc 1.13.0` 本来就在锁内**（`Cargo.lock:341`，含 `checksum = "53b4e5299ae8..."`
`source = registry+https://github.com/rust-lang/crates.io-index`），本条只是补
`aether-kernel-occt → cc` 这条**依赖边**（`[build-dependencies] cc = "1"` 后 cargo 必须记的记账），
属**零版本漂移、零新包、无需联网**。`[[package]]` 计数保持 **245**（与基线 `36b5091` 一致），
`cc` 条目本身没有任何行变化。

**未执行过任何会重写锁文件的命令**：全程没有 `cargo update`、没有 `cargo add`、没有
`cargo generate-lockfile`、没有 `cargo upgrade`。只跑过 `cargo build / test / clippy / fmt`，
且 `OCCT_ROOT` 与私有 `CARGO_TARGET_DIR` 全程固定。若后续复跑需要绝对保证，可加 `--locked`。
`Cargo.lock` 与 `Cargo.toml` 在**同一个 commit** 里提交，未拆开。

（任务书写"禁止改 `Cargo.lock`"与"加 `[build-dependencies] cc`"在 cargo 语义下无法同时字面成立；
取"不加包、不升版本、只加依赖边"的最小改动，并在此显式披露，Lead 已据此裁决放行。）

### 4.3 既有测试与断言变更：**1 处**

| 文件:行 | 原 | 新 | 理由 |
|---|---|---|---|
| `crates/aether-kernel/tests/wp_i8_gear.rs:28` | `#![cfg(all(feature = "occt", windows))]` | `#![cfg(feature = "occt")]` | 桥不再受 Windows 限制（动作 e）；该文件 5 条用例与断言**一字未改** |

**没有**放宽容差、**没有**删除任何测试、**没有**加 `#[ignore]`、**没有**把 `Err` 包装成 ok、
**没有**把环境故障伪报成"跳过"。`aether-kernel-occt` 既有 98 条用例全部仍绿。新增用例数按轮次递增、分别实测：
`4c1af1c` 9 条 → 汇总 **107**；FIX-A 加翻转用例后为 **108**；加奇异点用例后 **109**；
再加本条 `NaN` 带用例后为 **110 = 98 既有 + 12 新增**（rebase 到当前 master 之前实测）。
**最终交付树（已 rebase 到当前 master）实测 **114**：110 之上多出的 4 条来自同 crate 的 WP-18.4
lib 单测（该 WP 已合入 master，把 lib 单测二进制从 14 条加到 18 条）——不是本 WP 的用例。**

> **数字订正**：本行最初写 `107`（`4c1af1c` 时点快照），FIX-A 后应为 108 —— 已按实测更正；
> 两轮复审又各加 1 条用例（108 → 109 → 110）。最终交付树 rebase 到当前 master 后实测 **114**
> （+4 来自 WP-18.4 的 lib 单测）。全程**未删除、未削弱**任何用例来让旧数字成立。

### 4.4 `resolved`（10 条在本机实测通过的验收项 / 主张）

| # | 项 | 状态 | 证据 |
|---|---|---|---|
| 1 | `cargo fmt --all -- --check` | resolved（exit 0） | §2 #1 |
| 2 | `clippy -D warnings` | resolved（exit 0） | §2 #2 |
| 3 | `tests/` 新增 ≥5 条 FFI 用例 | resolved（12 条全绿） | §2 #3 |
| 4 | Windows 上 `wp_i8_gear` 在解除 `windows` cfg 后实跑 | resolved（5 passed） | §2 #4 |
| 5 | `--no-default-features` 仍可编译（显式 `Err` 降级保持） | resolved（exit 0） | §2 附加 #1 |
| 6 | `OCCT_ROOT` 缺省探测真的能找到 OCCT | resolved（指向不存在路径仍探测成功） | §2 附加 #3 |
| 7 | VS2022 标准路径兜底真的被用上 | resolved（日志引用 BuildTools 路径） | §2 附加 #4 |
| 8 | 曲率符号按面 orientation 归一（凸正腔负，无内壁特例） | resolved（翻转用例两组符号成立） | §2 用例表 + §1 (d) |
| 9 | 奇异点处**显式拒绝**（既不返 `Ok{0.0}` 也不返 `Ok{NaN}`） | resolved（锥顶 `Err`、规则点 `Ok`） | §2 用例表 |
| 10 | `NaN` 语义**可达且如实**（法向有、曲率无 ⇒ 四元组全 `NaN` + `G1`，绝不 `0.0`） | resolved：锥顶下 `1e-9` 参数处 `kmax/kmin/H/K` 全 `NaN`、`point_continuity=G1`；`1e-5` 处恢复有限值（`kmax=2.0e5 = 1/5e-6`）。真门槛是 `LProp_SurfaceUtils::IsTangentUDefined` 的 `\|D1\|² > theLinTol²`（`theLinTol = Precision::Confusion() = 1e-7`，`analysis_ffi.cpp:488`），带宽约 9 个数量级；`\|D1u × D1v\| = 4.47e-10` 时 `CSLib::Normal` 仍判法向有定义 | §2 用例表 + §5 订正记录 |

### 4.5 契约（未触碰）

**未触碰**任何契约（`aether-contracts` 与 `T15.0b_contract.md` 一行未改）。本 WP 只提供 crate 内
（`pub`）能力面，不往 `GeometryKernelTrait` 加方法——那属于 WP-18.2 的写域。

---

## 5. 未解决 / 风险 / 需要 Lead 决策的点（`not_covered` = 7）

| # | 项 | 性质 | 证据 / 现状 | 路由 |
|---|---|---|---|---|
| 1 | **Linux / 非 Windows 实跑** | `not_covered` | 本机无 Linux OCCT 归档与交叉工具链，未执行。CI 待跑确切的这两条：<br>`cargo test -j 1 -p aether-kernel-occt`<br>`cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear` | **WP-25.1 CI**（FIX-D） |
| 2 | **跨平台分支只有"代码无早退 + 探测生效"** | `not_covered` | 已证：`build.rs` 不再对 `target_os/target_env/target_arch` 早退；`OCCT_ROOT` 缺省探测与 VS 标准路径兜底在本机实测生效。**未证**：这些分支在 Linux 上真的编出 `has_*_ffi` 并跑过测试。读代码推断 ≠ 实跑 | **WP-25.1 CI**（FIX-D） |
| 3 | **面内 / 面对连续性维度** | `not_covered` | 报告只给 `BRep_Tool::MaxContinuity(edge)`，即**该边的最大连续性**，**不是某个面内**的连续性（OCCT 8 已移除 `Continuity(edge, face, shape)` 重载）。要"某边在某特定面 / 某对面上"的连续性属**结构变更**（报告要加面对维度），本 WP 按 FIX-B **不改签名、不扩结构** | **WP-21.1 评估**（FIX-B） |
| 4 | **`extract_brep_data` 用自定义行协议** | 设计取舍 | `# aether-brep-data v1` + `C/F/W/L/E` 定长 token 行、数字 `%.17g`。理由：本 crate 无 JSON 依赖，新增 serde_json 属越界。Rust 侧已解析成 `BrepData`/`BrepFace`/`BrepWire`/`BrepLoopEdge`/`BrepEdge` 结构体，若下游要 serde 只需加 derive | 无需决策，记录在案 |
| 5 | **`TopTools_IndexedMapOfShape` 在 OCCT 8.0 已 deprecated** | 技术债 | 仍存在、可用（`-W0` 下静默）。若 OCCT 升到删除该别名的版本，需换 `NCollection_IndexedMap<TopoDS_Shape, TopTools_ShapeMapHasher>` | 后续 OCCT 升级 WP |
| 6 | **"`occt` 开、桥缺"分支只做过编译级验证** | `not_covered` | 本机装着 OCCT 且探测能找到，正常构建进不去该分支；用一次临时探针（提交前删除，`grep AETHER_FORCE_NO_BRIDGE build.rs` = 0）强制该分支并过 `clippy -D warnings`。这只是"能编译且无告警"，**不是**端到端跑过降级行为 | 建议 Lead 在无 `OCCT_ROOT` 的机器上跑一次 |
| 7 | **Gate-S 用例未产出** | `not_covered`（**已路由**） | WP-18.1 的判据是 Rust 测试；K8/K9/D6/K10 用例的安装属 **WP-18.5** 的写域与判据。本 WP 未碰 `tools/gate_s/**`，也未产出 `cases/WP-18.1_*.json` | **WP-18.5**（FIX-C） |

> **本条订正（上一版 #8）**：曾把「法向有、曲率无 ⇒ `NaN`」写成**不可达**。实测证伪——
> 锥面顶点下 `1e-9` 参数处确实返回 `Ok` 且四个曲率全 `NaN`（带宽约 9 个数量级，门槛是
> `|D1|² > theLinTol²`，`theLinTol = Precision::Confusion() = 1e-7`；`|D1u × D1v| = 4.47e-10`
> 时法向仍定义，故上一版援引的 CSLib 条件不成立）。该项已改判 `resolved` 并移入 §4.4 第 10 行，
> 由 `surface_props_just_below_a_cone_apex_reports_nan_curvature` 实跑守住，不再计入 `not_covered`。

**其他仍需 Lead/下游确认的（非 `not_covered`，属口径交接）**

1. **曲率符号口径已按 FIX-A 落地，WP-18.2 直接沿用，不要二次取反**：`SurfaceProps::normal` 为**背离材料**法向；
   `kmax/kmin/H` 为**工程号（凸正腔负）**，即相对材料内向法向；`K` 与朝向无关。完整定义写在
   `analysis_bridge.rs` 的 `SurfaceProps` doc comment 里。
2. **Gate-S、契约、`tools/gate_s/**` 全部未触碰**（§4.5）。

### 附：本报告引用的原始日志

`raw/fmt_check.log`、`raw/clippy_occt.log`、`raw/test_aether_kernel_occt.log`、
`raw/test_wp_i8_gear.log`、`raw/build_no_default_features.log`、`raw/clippy_no_bridge_shape.log`、
`raw/proven_red_compile.log`、`raw/baseline_aether_kernel_occt.log`、`raw/baseline_wp_i8_gear.log`。
