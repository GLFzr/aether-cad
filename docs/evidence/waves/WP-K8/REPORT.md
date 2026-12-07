# WP-K8 REPORT — NURBS 控制网输入（档 3，R21 另一半 / M12 另一半）

- 分支：`task/WP-K8`（tip：见文末「交付状态」；master `3f463bf` 已 merge 入 `3ac5806`）
- 契约：`docs/evidence/T15.0b_contract.md` 追加 **Contract v3.6 D19**（纯追加，99 行；D1–D18 与 v3.0–v3.5.1 一字未改）
- 授权：Lead D-033（契约只增不改 + 本附录）+ `docs/NEXT_ROUND_PLAN_V3.md` §4.3 WP-K8
- 判据：`nurbs_patch_volume_matches_reference`、`nurbs_boolean_through_occt`、`invalid_nurbs_input_is_error`

---

## 1. 目标与范围

WP-K8 是「档 3：换内核级能力」的第一块：让 AETHER-CAD 接受**用户给的控制网**（而不是只认识球/锥/环这类闭式解析图元），
把它变成**真正的 B-Rep 自由曲面实体**，并让 NURBS 实体能参与布尔。

本轮交付并验证的能力（契约 v3.6 D19）：

1. **控制网 → 精确 `Geom_BSplineSurface`**：极点网格（行主序 `nu × nv`）、`degree_u/degree_v`、
   **展开的 clamped 节点向量**、可选权重（有理曲面）；由 OCCT 直接构造，**不插值采样点、不面片化**。
2. **开放 patch → 单侧壁实体**（`nurbs_patch`）：沿曲面 `+du × +dv` 侧加厚 `thickness_mm`。
3. **闭合 patch → 围成实体**（`nurbs_surface_solid`）：首末行/列重合的 clamped 网缝合成闭合壳。
4. **NURBS-NURBS 与 NURBS-解析体布尔**：走 OCCT B-Rep 布尔，返回真 B-Rep，失败显式 `Err`。
5. **纯解析构建（无 OCCT）显式 unsupported**：解析后端默认 `Err`；`--no-default-features` 的 OCCT 壳
   返回 `built without occt feature`；两者都**不得**用采样/面片替身冒充。
6. **非法输入全部 `Err`**：控制点数 < (deg+1)、节点向量长度/排序/两端重复度错、权重 ≤ 0 或长度错、
   非有限坐标、`nu*nv` 不符、`thickness ≤ 0`、开放网当闭合体、闭合网不闭合。

不做（明确越界，见 §4 `not_covered`）：R22（SSI/裁剪/偏置/Class-A）、周期节点表示、多片拼接、退化节点向量、
裁剪面、NURBS 法向/曲率通道、Windows MSVC 之外的 bridge。

---

## 2. 实现要点

### 2.1 契约增补（additive，默认 `Err`）

`crates/aether-contracts/src/lib.rs`（+60 行，零修改）：

- `pub struct NurbsPatchInput<'a> { control_points, nu, nv, degree_u, degree_v, knots_u, knots_v, weights }`
  —— 输入形式规范化（D19.1），文档写明 clamped 展开节点与「首末重合 = 闭合」约定。
- `GeometryKernelTrait::nurbs_patch(&NurbsPatchInput, thickness_mm, feature_tag)` **默认 `Err`**；
  `GeometryKernelTrait::nurbs_surface_solid(&NurbsPatchInput, feature_tag)` **默认 `Err`**。
- `ConstructiveOpKind` 追加 `NurbsPatch` / `NurbsSurface`（快照 op_kind 可区分两类步骤）。

### 2.2 OCCT 侧如何建 `Geom_BSplineSurface`（本 WP 的关键工程决定）

`cadrum` 0.9.2 **没有**控制网构造入口：它的 `Solid::bspline` 接受的是**采样点**并对点做 `GeomAPI_Interpolate`，
按 `interpolate_columns` 生成的是「过采样点的插值曲面」——用它实现 WP-K8 会静默交付**与用户请求不同**的曲面，
这正是 D17 禁止的 LIE。因此本 WP 用最小原生桥：

- `crates/aether-kernel-occt/build.rs`（341 行，**不新增任何 crate 依赖**，因此 `Cargo.lock` 不变）：
  用 `std` 发现 MSVC toolset（`AETHER_MSVC_TOOLS_DIR` → `PATH` 上的 `cl.exe` → `vswhere`）与
  Windows SDK，再解析 `OCCT_ROOT`（`inc/` + `win64/vc14/lib/`），以 `cl.exe` 编译
  `src/nurbs_ffi.cpp`、`lib.exe` 归档为 `aether_nurbs_ffi.lib`，并在 target OS/环境/架构不是
  Windows-MSVC-x86_64、或工具链/OCCT 头缺失时**只警告、不 emit `has_nurbs_ffi`**——
  此时 Rust 侧一律显式 `Err`，绝不回落到插值替身。
- `src/nurbs_ffi.cpp`（511 行）：
  - 把**展开 clamped 节点向量**重建成 OCCT 需要的（distinct knots, multiplicities），校验两端重复度
    `degree+1`、内部 `1..=degree`、严格非降；有理/非有理两种 `Geom_BSplineSurface` 构造；
  - `mode 0`（开放片）：`BRepBuilderAPI_MakeFace` + `BRepOffsetAPI_MakeThickSolid::MakeThickSolidBySimple(face, -t)`
    （OCCT 官方「给 face 加厚」入口；`MakeThickSolidByJoin` 是给既有 solid 抽壳，对裸 face 会原样返回）；
  - `mode 1`（闭合壳）：把同一张 `Geom_BSplineSurface` 切成 **4×4 参数网格的 16 张 trim face**，
    `BRepBuilderAPI_Sewing` 合成闭合壳 → `BRepBuilderAPI_MakeSolid` → 负体积则 `Reverse`。
    切分是**质量属性数值收敛**的构造：OCCT `BRepGProp` 在整球一张大面上做有理被积函数高斯积分收敛很慢
    （实测单面 0.51 % 面积误差、2 面 0.25 % 体积误差；16 面时体积/面积对闭式解 rel 0），
    曲面本身不变、不采样；
  - 结果用 `STEPControl_Writer::WriteStream` 序列化成 STEP 字节（`malloc` 缓冲 + `aether_nurbs_free`）。
- Rust 侧 `src/nurbs.rs`（405 行）：D19.1 全部校验 → 调 C ABI → `cadrum::Solid::read_step` 回内核句柄表。
  **交接保真校验**：STEP 转移前后 OCCT 质量属性必须一致到 rel 1e-9，否则拒绝该句柄——
  宁可 `Err`，也不把「变了形状的 body」交给调用方。

### 2.3 布尔如何走 OCCT

NURBS 体进入句柄表后就是 OCCT 的 `TopoDS_Solid`，`AutoKernel::boolean_op` 的既有路由
（`BackendRef::Occt` 操作数 → OCCT）直接适用；本 WP 在 `AutoKernel` 只补了两个 NURBS 入口：
`nurbs_patch` / `nurbs_surface_solid` **一律交给 OCCT 后端**，解析后端永不参与（`HybridGeometryKernel`
用 trait 默认实现返回 `unsupported`）。因此 NURBS-NURBS、NURBS-解析体布尔都走 OCCT B-Rep。

### 2.4 DSL 可达性（R21「用户可达」）

`crates/aether-lang/src/evaluator.rs`（+203 行）：

- `EvalVal` 追加 `Points(Vec<[f64;3]>)`（`points = [[x,y,z], ...]`）与 `Numbers(Vec<f64>)`
  （长度 > 3 的扁平数值表：`knots_u/knots_v/weights`）；长度 3 的标量表保持历史 `Vec3` 语义，
  不改变任何既有参数（center/axis/…）。
- 新算子 `nurbs_patch(...)`（需 `thickness`）与 `nurbs_surface(...)`；`points/nu/nv/degree_u/degree_v`
  必填，`knots_*`/`weights` 可省略（省略时构造**文档化的 uniform clamped 节点**，仍交给内核校验）。
- 校验/拒绝在**后端**完成（DSL 不修网、不改网），因此 DSL 层不会把坏网悄悄变成好网。

### 2.5 两构建行为差异

| 构建 | `nurbs_patch` / `nurbs_surface_solid` |
|---|---|
| 默认（`occt`，产品路径） | 精确构造 → 真 B-Rep 实体（本文所有 witness 都在此构建） |
| 解析（`-p aether-kernel` 无 `occt` feature） | `HybridGeometryKernel` trait 默认实现：`Err("... unsupported by this kernel (contract v3.6 D19 #N)")` |
| OCCT 壳（`-p aether-kernel-occt --no-default-features`） | `Err("built without occt feature")` |
| OCCT feature 开但原生桥不可用（非 MSVC / 缺工具链） | 校验通过后 `Err("the OCCT NURBS bridge is not available in this build ...")` |

---

## 3. 证据（命令 + 结果 + 数字）

全部 raw 日志在 `docs/evidence/waves/WP-K8/raw/`。环境：cargo 1.99.0 / rustc 1.99.0，
`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K8`（解析构建 `G:/newcad/target/WP-K8-analytic`），
`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`，
`RUST_TEST_THREADS=1`，所有 cargo 命令 `-j 1`，无 `tee | tail`。

### 3.1 判据测试（witness，默认 OCCT 构建）

```
cargo test -j 1 -p aether-kernel --features occt --test wp_k8_nurbs -- --nocapture --test-threads=1
→ test result: ok. 3 passed; 0 failed; 0 ignored  (13.45s)
```
（`raw/witness_kernel_nurbs.log`）

- `nurbs_patch_volume_matches_reference` **PASS**，两案例：
  - 平面 100×50 bilinear patch 厚 4 mm：`volume=19999.999999999996`（参考 20000，相对 2e-16）、
    `area=11200.000000000000`（参考 11200）——几何与积分都精确，故断言 rel 1e-9；
    并按 D19 #1 断言**加厚侧**：体积质心 `(50, 25, +2)` mm（±1e-6）——`+2` 证明材料在
    `+du × +dv`（+Z）侧，而不是 -normal 侧的 `-2`（体积/面积对两侧都成立，只有质心能区分；见 REVIEW B-7）；
  - **精确有理二次球面** r=10（9×5 极点，四分弧角点权重 `sqrt(2)/2`）：
    `volume=4188.790204786913` vs `4/3*pi*r^3=4188.790204786391`（相对 **1.3e-13**）、
    `area=1256.637061436022` vs `1256.637061435917`；包围盒 ±10 mm（绝对 1e-6，`Bnd_Box` 带面容差）。
  - STEP 导出含 `B_SPLINE_SURFACE`、**不含** `FACETED_BREP`（防止面片替身通过）；
  - `AutoKernel`（产品路由）与 `OcctKernel` 直接调用的体积一致。
- `nurbs_boolean_through_occt` **PASS**：
  - 两个精确 NURBS 球 r=10、心距 10 求交：`volume=1308.996936907` vs 闭式
    `pi*(4r+d)*(2r-d)^2/12 = 1308.996938996`，**相对 1.596e-9**；断言容差 1e-7，依据是
    OCCT 面容差 1e-7 mm 在约 4πr²=1257 mm² 交界面上导出的体积上界（≈9.6e-8 相对）；
  - NURBS 球（心 10,10,10）∩ **OCCT 盒原语**（`create_box` 的闭式参数盒 0..30, 0..30, 0..10，
    不是解析后端的体）= 半球：`2094.395102393`（与 2/3πr³ 精确一致）；
  - 布尔结果 STEP 仍含 `B_SPLINE_SURFACE` 且**不含** `FACETED_BREP`（REVIEW B-10；球与平面的 STEP 同样双向断言）。
- `invalid_nurbs_input_is_error` **PASS**：13 类非法输入全部 `Err` 且错误文本点名参数
  （控制点 < deg+1、节点长度错、节点乱序、未 clamped、零/负权重、权重长度错、NaN 控制点、
  `nu*nv` 不符、`thickness=0/-2.5`、开放网当闭合体、解析后端 `unsupported`）。

### 3.2 DSL 可达性（R21 用户可达）

```
cargo test -j 1 -p aether-lang --features occt --test wp_k8_nurbs_dsl -- --nocapture --test-threads=1
→ test result: ok. 4 passed; 0 failed; 0 ignored  (14.18s)
```
（`raw/witness_lang_dsl.log`）

- `dsl_exposes_nurbs_patch`：DSL 平面 patch 体积 20000，快照 `op_kind=NurbsPatch`；
- `dsl_exposes_nurbs_surface`：DSL 精确有理球体积 `4/3*pi*10^3`，`op_kind=NurbsSurface`；
- `dsl_nurbs_boolean_composition`：Gate-S 草案 model `nurbs_boolean_lens.aether` 的同一组合
  （`nurbs_surface` → `translate(base=...)` → `boolean_intersect(base=..., tool=...)`）经 DSL 求值：
  `volume=1308.996936907` vs 闭式 `1308.996938996`（相对 1.596e-9）——保证草案模型真的走到布尔；
- `dsl_rejects_invalid_nurbs_net`：坏节点向量 → `knots_u must have poles + degree + 1 = 2 + 1 + 1 = 4 values ..., got 3`；
  零厚度 → 点名 `thickness`；解析后端 → `unsupported`。

### 3.3 两构建验证

**默认（OCCT）产物套件**（要求命令）：
```
cargo test -j 1 --no-fail-fast -p aether-kernel -p aether-kernel-occt --features occt -p aether-lang
```
- **66 个 test-target，405 passed / 0 failed / 0 ignored，exit 0**（`raw/final_suite_merged.log`）。
  本结果在合并当前 master `7339d8f`（先合 `1550024`：含 gate-fix `ae127a2` 的 WP-D6 夹具修复与
  WP-I2/K11/K9 修复；后一次 merge 只带 3 个 docs 文件、不涉及代码）后取得，**不跳过任何测试**。
- K8 开发期（master `3f463bf`）同一命令曾出现 1 failed（WP-D6 的 CRLF 检出伪红，非本 WP）；
  该伪红已由 master `ae127a2` 修掉，历史日志与复现/对照保留在 `proven_red.json` 与 `raw/`（REVIEW B-12）。

**解析构建（无 OCCT feature）**：
```
cargo test -j 1 --no-fail-fast -p aether-kernel -p aether-lang
```
- **48 个 test-target，266 passed / 0 failed / 0 ignored，exit 0**
  （`raw/analytic_build_kernel_lang.log`）——NURBS 能力在解析构建下不编译，既有能力全部保持绿。
- 历史说明：K8 开发期那份 `analytic_build_kernel_lang.log` 是无 `--no-fail-fast` 的 **fail-fast 截断跑**
  （11 个 test-target 后停在 WP-D6 伪红处，10 ok + 1 failed；REVIEW B-2①）；本轮已按完整跑重采。

**OCCT 壳（`--no-default-features`）**：
```
cargo test -j 1 -p aether-kernel-occt --no-default-features --test nurbs_shell_without_occt -- --nocapture
→ test result: ok. 1 passed; 0 failed
  nurbs_patch -> built without occt feature
  nurbs_surface_solid -> built without occt feature
```
（`raw/analytic_shell_no_default_features.log`）

> 注：`cargo test -p aether-kernel-occt --no-default-features`（不带 `--test`）会连该 crate 既有的
> occt-only 测试一起编（`mesh_metadata.rs` 等未做 feature gate），那是 master 既有状态，不是 NURBS 引入；
> 壳行为用上面单 target 命令举证。

### 3.4 门禁

```
cargo fmt --all -- --check          → exit 0（raw/fmt_check.log）
cargo clippy -j 1 --workspace --all-targets -- -D warnings → exit 0（raw/clippy_workspace.log）
```

### 3.5 原生桥自测（与 Rust 独立）

`raw/bridge_selftest.log`（`cl /DAETHER_NURBS_FFI_SELFTEST` 直接编 `nurbs_ffi.cpp`）：
```
planar: volume=200.000000000000 area=460.000000000000 step_bytes=16911
sphere: volume=4188.790204786391 expected=4188.790204786391 rel=0.000e+00 area=1256.637061436 step_bytes=100448
selftest failures=0
```

### 3.6 proven-red（基线 master 上红）

基线 = **`3f463bf`（merge WP-D6/I2/I7 后的 master，即分支去掉本 WP 两个提交）**，在
`.worktrees/WP-K8-red`（detached）上把三份 WP-K8 测试拷入后运行同一命令：

| 命令 | 红证据 | exit |
|---|---|---|
| `cargo test -j 1 -p aether-kernel --features occt --test wp_k8_nurbs` | 19 个编译错误：无 `NurbsPatchInput`、无 `nurbs_patch`/`nurbs_surface_solid`（`OcctKernel` 与 `AutoKernel`）| 101 |
| `cargo test -j 1 -p aether-lang --features occt --test wp_k8_nurbs_dsl` | 无 `ConstructiveOpKind::NurbsPatch/NurbsSurface` 等 | 101 |
| `cargo test -j 1 -p aether-kernel-occt --no-default-features --test nurbs_shell_without_occt` | 无 `NurbsPatchInput`/trait 方法 | 101 |

三条都是**诚实的编译期红**（能力不存在），没有把它包装成行为失败；详见 `proven_red.json` 与
`raw/proven_red_*.log`。**版本说明（REVIEW B-9）**：红日志采集于 `1492e87`/`0a1107f` 时期的测试文件
（早于证据包里的 DSL boolean-composition 用例与 B-7/B-10 断言），日志行号对应那一版；红的原因是
「契约类型/方法/模块不存在」的编译失败，与之后新增的断言无关，故仍是有效 red。

### 3.7 Gate-S 用例草案 + case_change_record

- 草案：`docs/evidence/waves/WP-K8/gate_s_cases_draft.json`（WP-D6 结构；5 条，含 4 个 model probe）；
  逐案详情同目录 `gate_s_cases/wp_k8_nurbs.json`。
- 变更记录：`docs/evidence/gate_s/case_change_records/WP-K8.json`（additive，不需要新断言类型/新 step op）。
- `tools/gate_s/**` **未改动**。

---

## 4. 诚实边界

按计划 §1「报数规则」给出三个数：**`fixed=6` / `resolved=6` / `not_covered=10`**
（另有审查必修 B-1/B-2 的证据层修复 2 项，计入 §4.2 表末行，不计入能力 `fixed`）。

### 4.1 `fixed`（本 WP 实际修/建了什么）

1. **R21「用户可达自由曲面」另一半**：新增用户级控制网输入（DSL `nurbs_patch` / `nurbs_surface` +
   `GeometryKernelTrait` 两个方法），此前用户没有任何控制网入口。
2. **M12 的 NURBS 部分**：控制网 → 精确 `Geom_BSplineSurface` → 真 B-Rep 实体；不是插值/面片。
3. **NURBS 布尔**：NURBS-NURBS 与 NURBS-解析体布尔走 OCCT，返回真 B-Rep（此前 NURBS 体根本不存在）。
4. **契约 v3.6 D19**：输入形式、闭包约定、体积/面积口径、布尔/STEP 保真、非法输入、诚实性条款（纯追加）。
5. **两构建诚实拒绝**：解析构建与 `--no-default-features` 壳显式 unsupported（非静默成功、非面片替身）。
6. **构建工具链**：新增 `build.rs` 不引入 crate 依赖（`Cargo.lock` 0 变更），原生桥可选、缺失即拒绝。

### 4.2 `resolved`（判据层面被解决并已验证）

| 判据 | 状态 | 证据 |
|---|---|---|
| `nurbs_patch_volume_matches_reference`（2 案例） | resolved | witness 日志：平面 rel 2e-16、精确有理球 rel 1.3e-13 |
| `nurbs_boolean_through_occt` | resolved | 透镜 rel 1.596e-9（断言 1e-7）、半球精确、STEP 保 `B_SPLINE_SURFACE` |
| `invalid_nurbs_input_is_error` | resolved | 13 类非法输入全 `Err` 且点名参数 |
| 纯解析构建显式 unsupported | resolved | 解析断言 + shell 测试 `built without occt feature` |
| Gate-S 草案 + case_change_record | resolved（草案） | 见 §3.7；安装由 Lead/gate-fix 决定 |
| fmt / clippy / 两构建 | resolved | §3.3–3.4 |
| 审查必修 B-1：raw 证据入库 | resolved（证据层） | `git ls-tree -r HEAD --name-only \| grep WP-K8/raw/` 可见 18 个日志；`git add -f` 原因见 §3 开头 |
| 审查必修 B-2：三处报数订正 | resolved（证据层） | 本 REPORT §3.3/§5 与 `proven_red.json` 已按 raw 日志改正（analytic 截断说明、合并 master 后的 405 passed、三种 diff 口径） |

### 4.3 `not_covered`（明确不支持 / 未验，禁止解读为支持）

1. **R22 全部**：NURBS 曲面-曲面求交（SSI）、裁剪（trimmed patch）、偏置、Class-A 混合——属 WP-K9/后续。
2. **周期（periodic）节点表示**：只接受 clamped 节点向量；闭合用「首末行/列重合」表达。
   OCCT 内部 periodic 约定不暴露给用户。**双周期闭合网（如环面式）没有 witness**——
   同一缝合路径预期可行，但本 WP 不声称支持。
3. **裁剪面 / trim 边界**：控制网生成的曲面按整个参数域取面；不支持用户给 trim 边界。
4. **多片拼接**：一次只接受一个 tensor-product patch；多个 patch 缝合成一个实体的能力不做。
5. **退化节点向量/零长度参数区间**：非法输入；OCCT 构造失败会显式 `Err`，不做修复。
6. **自交曲面等几何有效性诊断**：由 OCCT `BRepCheck`/加厚失败给出 `Err`，不定位到控制点。
7. **NURBS 法向/曲率通道**：`AnalyticalSurface::NurbsPatch` 仍是 `None`（不编造导数），本 WP 不扩。
8. **原生桥平台**：只接 Windows-MSVC-x86_64；其它平台/工具链缺 → 显式 `Err`（不是面片回落）。
9. **既有 WP-D6 测试的 CRLF 检出伪红**：K8 开发期为真（非本 WP 引入），现已被 master `ae127a2`
   的夹具字节修复消除；历史举证保留（`raw/master_preexisting_dxf_failure.log`、
   `raw/dxf_preexisting_crlf_diagnosis_lf_fixture.log`），但当前口径是**要求命令全绿、不跳过**。
10. **「occt feature 开但原生桥不可用」的运行时拒绝路径无 witness**：该分支只在非 MSVC/缺 SDK/缺
    `OCCT_ROOT` 的构建里出现，本机 build.rs 总能编出桥（REVIEW B-8）；行为写在 §2.5 表中，
    但**未验**，不声称已验证。

---

## 5. 结论

WP-K8 把「用户给的控制网」变成了真实的 OCCT B-Rep 实体，并用**独立闭式 oracle** 钉住：
平面 patch 的 `area*thickness`（rel 2e-16）与精确有理二次球面的 `4/3πr³`（rel 1.3e-13）双案例通过，
NURBS-NURBS 布尔透镜体积 rel 1.596e-9，13 类非法输入全部显式拒绝，两构建行为符合 D19.4 诚实性。
三条判据均有**基线 master 上的编译期 proven-red**；`fmt`/`clippy` 干净；合并当前 master `7339d8f` 后
要求的测试命令 **66 target / 405 passed / 0 failed（不跳过任何测试）**，解析构建 **48 target / 266 passed / 0 failed**，
`--no-default-features` 壳 1 passed。

审查（`docs/evidence/waves/WP-K8/REVIEW.md`）必修 B-1（raw 日志入库）与 B-2（三处报数）已在本轮修复：
raw 日志用 `git add -f` 入库（`.gitignore` 的 `*.log` 只被一级 `!docs/evidence/*.log` 否定），
报数按 raw 日志逐条订正，并顺带处理 B-3/B-4/B-5/B-6/B-7/B-9/B-10/B-11/B-12 建议（B-8 保留在 not_covered）。

未覆盖部分（R22、periodic、裁剪、多片拼接等）在上文 §4.3 明确列出，不得当作已支持。

### 交付状态

- 分支：`task/WP-K8`（本轮基于 master `bbd9c6f` 修复 B-1/B-2，随后 `git merge master` 到 `1550024`
  （merge 提交 `14748cd`，merge 后重跑并重采全部证据），再 merge 到 `7339d8f`（merge 提交 `e5c6514`，
  该 master 增量只有 3 个 docs 文件、不含代码，故证据仍对应当前代码树）。
- WP-K8 能力提交：`1492e87`（实现）、`0a1107f`（fmt/clippy）、`3ac5806`（merge master `3f463bf`）；
  证据提交：`9edb1d0`；本轮审查修复提交见分支 tip（`git log -1`），并把 18 个 raw 日志 `git add -f` 入库。
- **两种 diff 口径**（REVIEW B-2③）：
  1. **代码+契约**（`3f463bf..3ac5806`）：**11 files / +2399 / -0**；
  2. **K8 证据提交后、合入 master 的树增量**（`3f463bf..9edb1d0`）：**20 files / +3384 / -0**（含证据）；
  3. **本轮 B-1/B-2 修复提交 `519e289`**（相对其父提交 `bbd9c6f`）：**28 files / +4454 / -77**
     ——18 个 raw 日志 `git add -f` 入库（`git ls-tree -r HEAD -- docs/evidence/waves/WP-K8/raw/`
     可见 20 项 = 18 个日志 + `README.md` + `final_diff_stat.txt`）、REPORT/proven_red/Gate-S 草案的报数订正、契约 D19.3 容差
     说明、build.rs 工具链信息、加厚侧与无 `FACETED_BREP` 断言（B-7/B-10）。完整 `--stat`/`--numstat`
     见 `raw/final_diff_stat.txt`（文件头记录了被测 commit）。
- 代码/测试文件（能力范围，口径 1）：
  - `crates/aether-contracts/src/lib.rs`（+60，纯 additive）
  - `crates/aether-kernel-occt/{build.rs, src/nurbs.rs, src/nurbs_ffi.cpp}` 新增
  - `crates/aether-kernel-occt/src/lib.rs`（+41）、`crates/aether-kernel-occt/tests/nurbs_shell_without_occt.rs` 新增
  - `crates/aether-kernel/src/auto_kernel.rs`（+25）、`crates/aether-kernel/tests/wp_k8_nurbs.rs` 新增
  - `crates/aether-lang/src/evaluator.rs`（+203）、`crates/aether-lang/tests/wp_k8_nurbs_dsl.rs` 新增
  - `docs/evidence/T15.0b_contract.md`（+99，纯追加；D19.3 容差口径在本轮按 REVIEW B-4 注明）
- 证据：`docs/evidence/waves/WP-K8/`（REPORT.md、REVIEW.md、proven_red.json、gate_s_cases_draft.json、
  gate_s_cases/、models/、raw/ 18 个日志）+ `docs/evidence/gate_s/case_change_records/WP-K8.json`
