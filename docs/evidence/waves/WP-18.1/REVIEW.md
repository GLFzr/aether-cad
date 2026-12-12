# WP-18.1 独立审查记录（`REVIEW.md`）

> 审查者：独立无记忆审查代理（未参与实现）
> 被审：`task/wp-18-1` @ **`92a893e`**（含首版 `4c1af1c` 与 Lead 裁决后的收口），基线 `master @ 36b5091`
> 工作树 `.worktrees/wp-18-1`；私有 `CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-1`；
> `OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；
> `cargo -j 1`（clippy `-j 2`）、`RUST_TEST_THREADS=1`；所有命令输出先落文件再 `tail`/`grep`，未用 `tee | tail`。
> 审查产生的临时探针（`examples/__review_probe.rs`、`examples/__review_nan.rs`）已在提交前删除，
> 提交后工作树仅余实现方原有的未跟踪 `logs/`（见问题 6）。

## 结论

**可信（准予合并）。**

- 写域 100% 落在白名单，未触碰 `vendor/cadrum/**`、`tools/gate_s/**`、`aether-contracts`、`apps/workbench-ui`；
- `wp_i8_gear.rs` 5 条既有用例的**断言 0 改动**；`Cargo.lock` 恰 +1 行（`+ "cc",`），`cc 1.13.0`，无新包、无 checksum 变动；
- 五类几何量（剖面 / 曲率恒等式 / 距离 / 有效性 / B-Rep）**由本审查方独立探针从 OCCT 真算出来**，且随尺寸/位置变化（10×20→12×20 周长 60→64；r=5→4 曲率 0.2→0.25；间距 20→24 距离 10→14）；
- 曲率符号**确实只由 `TopAbs_Orientation` 一个因子决定**，无"内壁/半径/面计数"特例分支（`analysis_ffi.cpp:479-481`），并由破坏性实验反证（去掉该因子后凸壁与孔壁曲率变得**完全相同**）；
- 两组破坏性验证均 红→绿 复现（exit 101 → 还原后 exit 0）；
- 现场复跑：`fmt` 0 / `clippy -D warnings` 0 / `aether-kernel-occt` **108 passed 0 failed 0 ignored** / `wp_i8_gear` **5 passed 0 failed 0 ignored**；
- `REPORT.md` 未把 Linux 谎报为绿（§2 判据 4 明确写"部分：Windows 实跑通过 / Linux 未在本机执行"），`fixed/resolved/not_covered = 7/8/7` 与实测名实相符，`not_covered` 未混入 `fixed`。

下列 6 条为**非阻塞**修正项（文档/口径/卫生），不改变上述结论。

---

## 1. 写域与红线（派单 §2）

### 1.1 改动文件全清单

```
$ git diff --name-only 36b5091..HEAD
Cargo.lock
crates/aether-kernel-occt/Cargo.toml
crates/aether-kernel-occt/build.rs
crates/aether-kernel-occt/src/analysis_bridge.rs
crates/aether-kernel-occt/src/analysis_ffi.cpp
crates/aether-kernel-occt/src/gear.rs
crates/aether-kernel-occt/src/lib.rs
crates/aether-kernel-occt/src/nurbs.rs
crates/aether-kernel-occt/tests/analysis_bridge.rs
crates/aether-kernel/tests/wp_i8_gear.rs
docs/evidence/waves/WP-18.1/{REPORT.md,proven_red.json,raw/*.log ×10}
```

22 条路径，**逐一落在**白名单内（`crates/aether-kernel-occt/{build.rs,Cargo.toml,src/*.cpp,src/*.rs,tests/**}`、
`crates/aether-kernel/tests/wp_i8_gear.rs`、`docs/evidence/waves/WP-18.1/**`、`Cargo.lock`）。

```
$ git diff --name-only 36b5091..HEAD | grep -E "^(vendor/cadrum|tools/gate_s|aether-contracts|crates/aether-contracts|apps/workbench-ui)"
NONE (clean)
```

未触碰点确认：`vendor/cadrum/**`、`tools/gate_s/**`、`aether-contracts`、`apps/workbench-ui` **均为 0 条**。
`git merge-base master HEAD` = `36b5091cc2e7c963d4977ff21ea52e85255cb6a0`；`36b5091..HEAD` 恰 2 个 commit（`4c1af1c`、`92a893e`）。

### 1.2 `wp_i8_gear.rs`：断言 0 改动

```
$ git diff -U0 36b5091..HEAD -- crates/aether-kernel/tests/wp_i8_gear.rs
@@ -25,4 +25,4 @@
-// The involute-gear / helical / thread witnesses need the OCCT NURBS bridge. `build.rs` compiles
-// that bridge with MSVC (`cl.exe` / `lib.exe`), so `has_nurbs_ffi` can never be set on a non-Windows
-// host and every assert below would panic there for a toolchain reason rather than a geometry one.
-#![cfg(all(feature = "occt", windows))]
+// The involute-gear / helical / thread witnesses need the OCCT NURBS bridge. Since WP-18.1 that
+// bridge is built by `cc` for every toolchain it can drive (Windows MSVC/GNU, Linux GCC/Clang), so
+// the `windows`-only restriction is gone: the witnesses run wherever the `occt` feature builds.
+#![cfg(feature = "occt")]
```

**实测判定**：整个文件的 diff 只有这一个 hunk；**第 25–28 行**（3 行注释 + 1 行 cfg）被替换，
5 条用例的函数体与全部 `assert_*` **一字未动**。派单原话"只有第 28 行"在字面上偏窄——注释也被同步改写，
但**没有任何断言改动**。见问题 1（非阻塞）。

### 1.3 `Cargo.lock`：恰 1 行

```
$ git diff 36b5091..HEAD -- Cargo.lock
@@ -85,6 +85,7 @@ version = "0.1.0"
 dependencies = [
  "aether-contracts",
  "cadrum",
+ "cc",
 ]

$ grep -c '^\[\[package\]\]' Cargo.lock
245
$ grep -n '^name = "cc"' -A3 Cargo.lock
341:name = "cc"
342-version = "1.13.0"
343-source = "registry+https://github.com/rust-lang/crates.io-index"
344-checksum = "53b4e5299ae8fd0d9e848f3efafd5b4feed729b8c731df9d62375cb1efdc3f4e"
```

`+1/-0` 行、无新增 `[[package]]`（差值 0，总数 245 与基线一致）、`cc` 原生在锁内且版本 `1.13.0`、
checksum 未变。**通过**。

### 1.4 无被删 / 被跳过的测试

```
$ git diff 36b5091..HEAD | grep -nE "^-.*#\[(test|ignore)\]"
NONE
$ grep -rn "#\[ignore\]" crates/aether-kernel-occt/
NONE
```

`aether-kernel-occt` 二进制数 19 → 20、用例数 98 → 108（+10 新增，0 删除），与 §6 复跑一致。**通过**。

---

## 2. 真几何核验（派单 §3，本审查方独立探针，非被测断言）

方法：写临时 `crates/aether-kernel-occt/examples/__review_probe.rs`，只调公开 API
（`create_box` / `create_cylinder` / `boolean_op` / `occt_section_slice` / `occt_surface_props` /
`occt_min_distance` / `occt_check_solid` / `occt_extract_brep_data` / `occt_brep_bytes` /
`decode_brep` / `check_solid`），期望值一律由**调用方要求的几何**解析算出，不读被测断言。
运行：`cargo run -j 1 -p aether-kernel-occt --example __review_probe` → `PROBE_EXIT=0`。

### 2.1 剖面

```
SECTION 10x20x30: perimeter=60.000000000000 edges=4 samples=44 z_span=0.000e0 x_span=10.000000000000 y_span=20.000000000000 analytic_perimeter=60.000
SECTION 12x20x30: perimeter=64.000000000000 edges=4 samples=44 z_span=0.000e0 x_span=12.000000000000 y_span=20.000000000000 analytic_perimeter=64.000
```

周长 `60.000000000000`（=2(10+20)）、4 条边、44 个采样点 `z_span=0` 全部精确落在 `z=15`。
**换尺寸 10→12 后周长变 64、x 跨度变 12**，与解析值同步 → 不是常量。**通过**。

### 2.2 曲率恒等式（两条同时成立）

```
CURV convex r=5: radius=5.000000000000 normal_dot_radial=+1.000000000000 kmax=+0.200000000000 kmin=-0.000000000000 H=+0.100000000000 K=-0.000000000000e0 H_ident_err=0.000e0 K_ident_err=0.000e0
CURV convex r=4: radius=4.000000000000 normal_dot_radial=+1.000000000000 kmax=+0.250000000000 kmin=-0.000000000000 H=+0.125000000000 K=-0.000000000000e0 H_ident_err=0.000e0 K_ident_err=0.000e0
CURV hole r=5: radius=5.000000000000 normal_dot_outward_radial=-1.000000000000 kmax=+0.000000000000 kmin=-0.200000000000 H=-0.100000000000 K=-0.000000000000e0 H_ident_err=0.000e0 K_ident_err=0.000e0
```

`H=(kmax+kmin)/2` 与 `K=kmax·kmin` 的**残差均为 0.000e0**（不是"只对一条"）。
`r=5→4` 时 `kmax` 由 `0.2→0.25`、`H` 由 `0.1→0.125`，跟着半径变 → 不是常量。**通过**。

### 2.3 距离

```
DIST offset=20: distance=10.000000000000 analytic=10.000 point_a_x=10.000000000000 point_b_x=20.000000000000 solutions=4
DIST offset=24: distance=14.000000000000 analytic=14.000 point_a_x=10.000000000000 point_b_x=24.000000000000 solutions=4
```

恰 `10.000000000000`，最近点 `x=10` / `x=20`；改为相距 24 后距离 `14`、最近点 `x=10`/`x=24` 同步变化。**通过**。

### 2.4 有效性

```
VALID: is_valid=true solid=1 shell=1 face=6 edge=12 vertex=8 tol_min=1.000e-7 tol_max=1.000e-7 tol_under_1e-3=true status="no_error"
```

1 solid / 1 shell / 6 face / 12 edge / 8 vertex，容差 `1.0e-7 < 1e-3`。**通过**。

### 2.5 B-Rep 报告

```
BREP box: faces=6 planes=6 edges=12 line_edges=12 rational_edges=0 loop_edges=24 loop_line_edges=24 pcurve_missing=0 per_face=["1w:4","1w:4","1w:4","1w:4","1w:4","1w:4"] bspline_faces=0 outer_wires=6
NURBS: surface=BSpline deg_u=1 deg_v=1 rational=false ub=[0.000000,1.000000] vb=[0.000000,1.000000]
NURBS: bspline_face_count=1
```

6 平面 + 12 直线边 + **24 条面环边 pcurve 缺失数 = 0**（每面 1 外环 4 边）；
NURBS 体被判为 `BSpline`、次数 1×1、`rational=false`（用一张 33×7 的不同尺寸控制网验证，分类跟着曲面走）。**通过**。

### 2.6 往返与诚实失败

```
ROUNDTRIP: bytes=4512 faces=6 edges=12 volume_decoded=6000.000000000 volume_body=6000.000000000 rel_err=0.00e0
GARBAGE #0 len=18:   is_err=true msg="check_solid: BinTools::Read failed: "
GARBAGE #1 len=4:    is_err=true msg="check_solid: BinTools::Read failed: "      # 真 0x00 0x01 0x02 0x03
GARBAGE #2 len=0:    is_err=true msg="check_solid: the B-Rep payload is empty (0 bytes); …"
GARBAGE #3 len=4096: is_err=true msg="check_solid: BinTools::Read failed: "      # 4096 个零字节
```

体积 6000 往返零漂移；4 类垃圾载荷**全部 `Err`**，无一被静默当成"valid / distance 0"。
（其中真 NUL 字节与 4096 零字节是本审查方额外补的，比仓库用例更强。）**通过**。

---

## 3. 曲率符号口径（派单 §4，Lead 裁决执行核验）

### 3.1 实现路径：只有 orientation 一个因子

```
analysis_ffi.cpp:479  const bool reversed = (face.Orientation() == TopAbs_REVERSED);
analysis_ffi.cpp:480  const double normal_sign   = reversed ? -1.0 :  1.0;   // 报告法向 = 背离材料
analysis_ffi.cpp:481  const double curvature_sign= reversed ?  1.0 : -1.0;   // 报告曲率 = 相对材料内向
analysis_ffi.cpp:515  double larger  = curvature_sign * properties.MaxCurvature();
analysis_ffi.cpp:516  double smaller = curvature_sign * properties.MinCurvature();
analysis_ffi.cpp:520  if (larger < smaller) { swap(larger, smaller); swap(max_direction, min_direction); }
analysis_ffi.cpp:526  const double mean = curvature_sign * properties.MeanCurvature();
analysis_ffi.cpp:527  *out_gaussian = properties.GaussianCurvature();      // K 与朝向无关
```

全仓检索确认**没有第二处**取号逻辑：

```
$ grep -rn "curvature_sign|normal_sign|Orientation()" crates/aether-kernel-occt/src/ crates/aether-kernel-occt/tests/
analysis_ffi.cpp:312  … (edge.Orientation() == TopAbs_REVERSED ? 1 : 0) …    # B-Rep 报告里的 pcurve 反向位，与曲率无关
analysis_ffi.cpp:479/480/481/501-503/515/516/526                              # 唯一的取号站点
```

Rust 侧 `lib.rs:366-378`（`occt_surface_props`）与 `analysis_bridge.rs:653-708`（`surface_props`）
**只做转发**，不二次取号。代码中不存在半径判断、面下标判断、面计数判断或"内壁"分支。
**判定：负号真来自 `TopAbs_Orientation`，无特例分支。**

### 3.2 实测值（与 Lead 裁决逐项一致）

| 场景 | 期望（Lead 裁决） | 本审查方实测 |
|---|---|---|
| 实心外壁 `r=5`（FORWARD） | `kmax=+0.2 / kmin=0.0 / H=+0.1 / K=0` | `kmax=+0.200000000000 / kmin=-0.000000000000 / H=+0.100000000000 / K=-0.000000000000e0`，法向背离轴（`normal·radial=+1.000000000000`） |
| 同半径通孔壁 `r=5`（REVERSED） | `kmax=0.0 / kmin=-0.2 / H=-0.1 / K=0` | `kmax=+0.000000000000 / kmin=-0.200000000000 / H=-0.100000000000 / K=-0.000000000000e0`，法向指入孔（`normal·outward_radial=-1.000000000000`） |

（`-0.000000000000` 是 `-0.0`，比较时按 0 处理，`assert_near_zero` 通过。）

### 3.3 "未定义曲率仍是 NaN（不是 0.0）"

源码级确认：

```
analysis_ffi.cpp:541-549
    } else {
        // Honest: no curvature at this parameter. Report NaN, never a fabricated 0.
        const double undefined = std::nan("");
        … out_gaussian/out_mean/out_max_curvature/out_min_curvature/两个主方向 全部置 NaN
```

**未能构造实跑触发**：尝试用 degree 2 + 内部二重节点（仅 C1）的 B-Spline 面在 `u=0.5` 处求值，
`nurbs_patch` 先被 knot 夹紧校验挡回；改成合法夹紧 `nu=5 / [0,0,0,0.5,0.5,1,1,1]` 后建面成功，
但该处 `IsCurvatureDefined()` 仍为真、曲率报 `0.0`（该方向本就是平的），`point_continuity=G2`。
结论：**代码分支写的是 `NaN`（不是 `0.0`），但当前套件无实跑覆盖** → 记问题 3（非阻塞）。

---

## 4. 破坏性验证（派单 §5，亲手做 2 组，均 红→绿 复现）

### D1 — 去掉 REVERSED 取反

改动：`analysis_ffi.cpp:481` → `const double curvature_sign = 1.0;`（orientation 因子移除）

```
$ cargo test -j 1 -p aether-kernel-occt --test analysis_bridge curvature_sign_follows_the_face_orientation
D1_TEST_EXIT=101
thread 'curvature_sign_follows_the_face_orientation' panicked at tests\analysis_bridge.rs:48:5:
test result: FAILED. 0 passed; 1 failed; 0 ignored; …
the convex wall and the cavity wall have the same |curvature| at radius 5:
  actual=0.00000000000000000e0, expected=2.00000000000000011e-1, relative=2.000e-1 > 1.0e-9
```

同时用独立探针在破坏版上取值（这是"单因子"的决定性反证）：

```
CURV convex r=5: … kmax=+0.000000000000 kmin=-0.200000000000 H=-0.100000000000   normal_dot_radial=+1.000000000000
CURV hole   r=5: … kmax=+0.000000000000 kmin=-0.200000000000 H=-0.100000000000   normal_dot_outward_radial=-1.000000000000
```

去掉该因子后**凸壁与孔壁的曲率变得完全相同**（法向仍不同），说明二者的符号差**只**来自朝向，
不可能来自几何或别的隐藏分支。

还原：`git checkout -- crates/aether-kernel-occt/src/analysis_ffi.cpp` → `D1_RESTORED_EXIT=0`，
`test curvature_sign_follows_the_face_orientation ... ok`。

### D2 — 让桥忽略载荷（`BinTools::Read` 结果被固定 10×10×10 盒顶替）

改动：`read_shape()` 内注入 `shape = BRepPrimAPI_MakeBox(10,10,10).Shape(); return true;`

```
$ cargo test -j 1 -p aether-kernel-occt --test analysis_bridge
D2_TEST_EXIT=101
test section_slice_of_box_is_the_ten_by_twenty_rectangle ... FAILED
test surface_props_on_cylinder_flank_is_parabolic ... FAILED
test curvature_sign_follows_the_face_orientation ... FAILED
test min_distance_between_two_boxes_is_the_gap ... FAILED
test extract_brep_data_reports_a_bspline_surface_for_a_nurbs_body ... FAILED
（另 5 条 ok）
section perimeter: actual=0.00000000000000000e0, expected=6.00000000000000000e1, relative=1.000e0 > 1.0e-9
distance between the two boxes: actual=0.00000000000000000e0, expected=1.00000000000000000e1, relative=1.000e0 > 1.0e-9
```

**5 条几何用例同时变红**，说明它们测的是载荷里的真几何，不是常量自证。
耐人寻味的是 `analysis_bridge_refuses_a_garbage_brep_payload` 仍 **ok**——因为垃圾载荷在
`BinTools::Read` 处先抛异常返回，根本走不到注入点，反证拒绝路径来自真实读取失败。

还原：`git checkout -- …/analysis_ffi.cpp` → `D2_RESTORED_EXIT=0`，`test result: ok. 10 passed; 0 failed`，
探针复得 `perimeter=60.000000000000`、`kmax=+0.200000000000`、`distance=10.000000000000`。

两次还原后 `git diff --stat -- crates/aether-kernel-occt/src/analysis_ffi.cpp` 均为空输出。

---

## 5. 现场复跑与构建证据（派单 §6）

```
$ cargo fmt --all -- --check                        → FMT_EXIT=0（无输出）
$ cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings
                                                    → CLIPPY_EXIT=0
$ cargo test -j 1 -p aether-kernel-occt             → 通过
$ cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear → GEAR_EXIT=0
```

**本审查方亲手跑出的计数**：

| 套件 | 二进制 | passed | failed | ignored |
|---|---|---|---|---|
| `aether-kernel-occt`（全量） | 20 | **108** | **0** | **0** |
| ├ 其中 `tests/analysis_bridge`（新） | 1 | **10** | 0 | 0 |
| └ `wp_i8_gear`（`--features occt`） | 1 | **5** | 0 | 0 |

与实现方声称（108 / 0 / 0、5 passed）及已提交 `raw/test_aether_kernel_occt.log`（20 二进制 / 108 passed）
三方一致；基线 `raw/baseline_aether_kernel_occt.log` 复算为 19 二进制 / 98 passed，`+10` 与新增用例数吻合。

**OCCT 真的被用上**（`$CARGO_TARGET_DIR/debug/build/aether-kernel-occt-*/output` 与本次 clippy 重放）：

```
cargo:warning=aether-kernel-occt: Visual Studio toolset 14.44.35207 taken from the standard install path
  (C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\cl.exe)
cargo:warning=aether-kernel-occt: native bridges built: OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD
  (headers …\inc), target x86_64/msvc
cargo:rustc-cfg=has_nurbs_ffi
```

VS 工具集取自标准安装路径（**不经过 `vswhere`/COM**），OCCT 头文件与库来自 `OCCT_ROOT`。
`OUT_DIR/native_bridge.compile.log` 存在且非空。

**`TKHLR`/`TKDEIGES`**：

```
$ grep -rn "TKHLR\|TKDEIGES" crates/aether-kernel-occt/
crates/aether-kernel-occt/build.rs:36        （注释：说明本仓库预编译包不含这两个库）
crates/aether-kernel-occt/src/analysis_ffi.cpp:7,8（注释）
```

只有 3 处**注释**，没有任何 `#include`、没有链接项、没有 API 调用 → 实质满足"只用已链接的 20 个库"。
但派单要求"必须为空"在字面上**不满足**，见问题 5（非阻塞）。

**诚实失败路径复跑**：`analysis_bridge_refuses_a_garbage_brep_payload ... ok`、
`section_slice_refuses_a_degenerate_cutting_plane ... ok`，加上本审查方额外 2 类更狠载荷（真 NUL 字节、
4096 零字节）同样 `Err`——失败路径不是静默空结果。

---

## 6. `REPORT.md` 诚实性（派单 §7）

| 检查项 | 实测 | 结论 |
|---|---|---|
| §2 判据 4 是否如实写成「部分」 | `REPORT.md:134` 原文「**部分：Windows 实跑通过 / Linux 未在本机执行**（本机无 Linux OCCT 归档与交叉工具链）」，并列出 CI 待跑的两条确切命令 | **如实，未谎报为绿** |
| `fixed=7` | §4.0 逐条 7 行（build.rs 早退 / vswhere / 头文件布局 / OCCT_ROOT 探测 / nurbs 守卫 / gear 守卫 / wp_i8_gear cfg） | 数目相符 |
| `resolved=8` | §4.4 逐条 8 行，均为本机实测项（fmt、clippy、新增用例、wp_i8_gear、no-default-features、OCCT_ROOT 探测、VS 兜底、曲率符号） | 数目相符 |
| `not_covered=7` | §5 逐条 7 行（Linux 实跑、跨平台分支未实跑、面内连续性、行协议取舍、`TopTools_IndexedMapOfShape` deprecated、"桥缺"分支仅编译级、Gate-S 用例） | 数目相符 |
| 是否把 `not_covered` 混进 `fixed` | 7 条 fixed 与 7 条 not_covered **交集为空**；"Linux 未跑"留在 not_covered，未被算作 fixed | **未混** |
| §4 是否贴 `Cargo.lock` 原文 + 声明未跑 update | `REPORT.md:241-254` 贴出的 hunk 与 `git diff` **逐字一致**（含 `index c1f07c3..3fab258`、`@@ -85,6 +85,7 @@`）；`:262-264` 明确"全程没有 `cargo update` / `cargo add` / `cargo generate-lockfile` / `cargo upgrade`"，并给 `--locked` 复跑建议 | 与现场一致（历史命令无法证否，但 1 行 diff 无相反证据） |
| §2 数字 vs 已提交 raw 日志 | raw 日志复算 20 二进制 / 108 passed / 0 failed / 0 ignored，与 §2 #3 一致 | 一致（§4.3 的 107 除外，见问题 2） |

**交叉验证一条实现方自述**：§1(d) 称"`r=5` 外法向圆柱**原始**值 `kmax=0 / kmin=-0.2 / H=-0.1`"。
本审查方 D1 实验（移除 orientation 因子）实测 FORWARD 侧恰为 `kmax=+0.000000000000 / kmin=-0.200000000000 /
H=-0.100000000000` → **自述属实**，FIX-A 的取号方向与"凸为正"目标自洽。

---

## 7. 问题清单（文件:行号 / 为什么是问题 / 是否阻塞）

| # | 位置 | 问题 | 阻塞 |
|---|---|---|---|
| 1 | `crates/aether-kernel/tests/wp_i8_gear.rs:25-28` | 派单口径称"只有第 28 行被去掉"，实际是 3 行注释 + 1 行 cfg 共 4 行替换；`REPORT.md:232` 又写成"2 行"。断言确实 0 改动，但**行数与描述不符**，会让后续审计者误判改动面。 | 否（文档口径） |
| 2 | `docs/evidence/waves/WP-18.1/REPORT.md:277` | 写"既有 98 条用例全部仍绿（现共 **107**）"，与同文件 `:7`、`:133` 及 raw 日志的 **108** 矛盾（98+10=108）。内部数字不一致，属诚实性笔误。 | 否（文档笔误） |
| 3 | `crates/aether-kernel-occt/src/analysis_ffi.cpp:541-549` | `NaN` 分支实现正确（`std::nan("")`，未伪造成 `0.0`），但**无任何用例实跑覆盖**；`REPORT.md:114` 将其作为已完成口径陈述，未标注"运行期未覆盖"。本审查方两次尝试构造 C1 点未能触发。 | 否（覆盖缺口，建议补 D 类用例或显式标注） |
| 4 | `crates/aether-kernel-occt/tests/analysis_bridge.rs:511` | 第三个"垃圾载荷"`b"\x00\x01\x02\x03"` 在源码里是**字面反斜杠文本**（18 个可打印字节），不是 4 个真 NUL 字节；报告 `:117` 的写法与代码**一致**（非谎报），但用例的"二进制垃圾"覆盖弱于字面观感。本审查方已用**真 NUL 字节 + 4096 零字节**独立补测（全部 `Err`），结论不变。 | 否（用例强度，非报告问题） |
| 5 | `crates/aether-kernel-occt/build.rs:36`、`src/analysis_ffi.cpp:7-8` | 派单要求 `grep -rn "TKHLR\|TKDEIGES"` **为空**；实际有 3 处命中，但全为注释，无 include / 无链接 / 无调用。实质要求（只用已链接 20 库）已满足，字面要求未满足。 | 否 |
| 6 | 工作树 `logs/`（未跟踪） | 实现方遗留 `logs/{analysis_ffi.fixed.cpp, build.rs.bak, patch_report{,2,3,4}.py, patch_tests.py, capture_baseline.sh, clout/a.obj, …}`，`*.log` 之外的文件未被 `.gitignore` 覆盖，导致 `git status --short` 不干净。**不污染 diff、未提交**；且 `logs/analysis_ffi.fixed.cpp` 与已提交 `src/analysis_ffi.cpp` **逐字节相同**（`diff` 0 行），可作"被测代码 = 提交代码"的旁证。本审查方**未删除**他人产物。 | 否（卫生） |
| 7 | `docs/evidence/waves/WP-18.1/REPORT.md:220` | "改动文件（11 个）"——表格 11 行，实际 `git diff --name-only` 为 **22 条路径**（含 10 个 `raw/*.log`、`proven_red.json`、`REPORT.md`）。统计口径只数代码文件，易被读成"未新增文档"。 | 否（口径） |
| 8 | `crates/aether-kernel-occt/tests/analysis_bridge.rs`（新文件内部） | `4c1af1c → 92a893e` 之间，曲率用例的期望值**整组翻号**（`kmin=-0.2/H=-0.1` → `kmax=+0.2/kmin=0/H=+0.1`）。这是 Lead 裁决驱动的合法重写（旧值是支撑曲面参数法向的原始号），本审查方已用独立解析值（`|k|=1/r`、凸为正）与 D1 实验交叉验证；但**必须在评审记录中披露**，避免被误读成"改断言迁就实现"。 | 否（已核，属披露项） |

---

## 8. 审查过程产物与清理

- 临时探针：`crates/aether-kernel-occt/examples/__review_probe.rs`、`examples/__review_nan.rs` → **已删除**，
  `examples/` 目录一并移除；未改动任何被测文件/断言（两次破坏性改动均已 `git checkout --` 还原）。
- 审查日志（`*.log`，被 `.gitignore:18` 忽略，不入库）：`logs/review/{test_occt_full,fmt,clippy,wp_i8_gear,probe,D1_test,D1_probe,D1_restored,D2_test,D2_probe,D2_restored,probe_restored,nan_probe,nan_probe2}.log`。
- 提交前 `git status --short` 仅余实现方原有未跟踪 `logs/`（问题 6），无本审查方残留。
