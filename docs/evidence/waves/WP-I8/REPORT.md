# WP-I8 报告 — 齿轮 / 螺旋 / 螺纹真几何（档 3，register S3）

> 分支：`task/WP-I8`（worktree `.worktrees/WP-I8`）｜前置：`task/WP-K8`（NURBS/BSpline，已 merge 进 master 后并入本分支）｜
> 私有 target：`G:/newcad/target/WP-I8`｜判据：`involute_gear_volume_matches_closed_form`（S3 解禁条件）
> 契约：`docs/evidence/T15.0b_contract.md` 文末追加 **Contract v3.9 附录（D22，纯追加）**，D1–D21 一字未改。编号说明：v3.7 D20 已由 WP-K9（容差体系）占用、v3.8 D21 已由 WP-SLIE（多体聚合）登记，本附录按 Lead 指示取 v3.9 D22。
> 授权：Lead 对 WP-I8 的"只增不改"契约授权（D-016/D-017/D-033 先例）。

## 1. 目标与范围

V3 §4.5 的 WP-I8 要求「渐开线/螺旋真几何」，S3 解禁条件是三件事同时成立：
`involute_gear_volume_matches_closed_form` 绿、相对误差 ≤1e-6、**几何为真曲面（非折面近似）**。
本 WP 交付：

1. **渐开线齿轮（真几何）**：齿面为基圆渐开线的**真曲线**（B 样条曲线插值精确渐开线采样点），
   齿顶/齿根为精确圆弧，齿根到基圆为精确径向直线，拉伸成真 B-Rep；参数含模数 `m`、齿数 `z`、
   压力角 `α`、齿宽 `b`、孔半径、**变位系数 `x`**、侧隙。
2. **螺旋图元**：平面截面沿 `+Z` 螺旋扫掠成体（半径/螺距/圈数/旋向），侧面为扫掠真曲面。
3. **米制三角螺纹（实验性）**：小径核心圆柱 + 螺旋扫掠 ISO 68-1 基本牙型环脊的切槽构造，
   是真螺旋螺纹（**非光孔**），但体积口径未与 ISO 端部约定对齐 → 记为 `not_covered`（§4）。
4. **产品可达性**：AutoKernel 路由 + DSL 算子 `gear` / `helix` / `thread`。
5. **独立 oracle 判据**：测试中按定义做 16 点 Gauss-Legendre 数值积分，并与 Green 定理闭式互校
   （一致到 1e-12），再与实测 B-Rep 体积比较；**不使用实现自身几何反算体积当 oracle**。

## 2. 实现要点

### 2.1 契约（additive，默认 `Err`）

`crates/aether-contracts/src/lib.rs`（+~200 行，零修改）：`InvoluteGearSpec` / `HelicalSweepSpec` /
`MetricThreadSpec` 三个规格结构体；`GeometryKernelTrait::involute_gear_solid` / `helical_solid` /
`metric_thread_solid` 三个方法（默认 `Err("unsupported ... v3.9 D22 #N")`）；
`ConstructiveOpKind::{InvoluteGear, HelicalSweep, MetricThread}`。文档条款见 Contract v3.9 D22.1–D22.5。

### 2.2 OCCT 原生桥（`crates/aether-kernel-occt/src/gear_ffi.cpp`，~700 行）

沿用 WP-K8 的模式（`build.rs` 用 `cl.exe` 直编 C++、STEP 字节回读进 `cadrum::Solid` 句柄表，
不新增 crate 依赖、`Cargo.lock` 不变）：

- **齿轮**：每齿两条渐开线齿面各用 `GeomAPI_Interpolate`（24 个按弧长均匀的精确渐开线采样点、
  均匀参数、容差 1e-12）插值成 **B 样条曲线**；齿顶/齿根 `Geom_Circle` 精确圆弧；齿根径向
  `Geom_Line`；装配成闭合 wire → 平面 face → `BRepPrimAPI_MakePrism` → 真 B-Rep。
  **齿根 trochoid/滚齿过渡曲线不在本 WP**（标准简化全齿高廓，见 §4）。
- **螺旋**：截面顶点各引一条精确螺旋线（均匀参数插值），每条截面边由两条螺旋线的极点张成
  **直纹 `Geom_BSplineSurface`**（同一曲面参数化，v 次 1），按圈切段 + 两个平面端面缝合为实体。
- **螺纹**：螺旋扫掠的牙型沟槽实体作为刀具，从大径圆柱上**布尔切除**（真螺旋牙）。
- 三者在桥内用 OCCT 质量属性自检，再序列化为 STEP 字节；Rust 侧 STEP 回读后校验前后体积/面积
  一致（1e-9），不一致就拒绝句柄。

### 2.3 测量口径的关键工程决定（诚实披露）

产品体积字段来自 cadrum `Solid::volume()` = OCCT **非自适应** `BRepGProp::VolumeProperties`。
实测该积分对**多跨度 B 样条修剪面**欠分辨：同一齿轮几何用自适应积分/定义级积分为 1e-8 量级，
而产品上报值初始差 **1.9e-4**。这不是几何错误而是测量误差。本 WP 的处理：
把每条齿侧面按参数切成 6 片（24 采样点 × 6 片 → 每片 4 跨度），使非自适应积分收敛，
产品上报体积从 1.9e-4 降到 **8.8e-7**，仍保持真曲面（切面是同一曲面的面划分，不是几何替换；
桥内用自适应积分自检切前/切后体积一致）。**没有**用"把 STEP 撑到 46MB 的 96×24 配置"过判据
（该配置实测 STEP 46 MB，已弃用；最终 4.0 MB）。此测量边界写入 Contract v3.9 D22.4.3 与 §4
`not_covered`，后续应由容差/质量属性 WP 把自适应口径接入产品字段。

### 2.4 路由与 DSL

- `AutoKernel`：三个方法一律路由到 OCCT 后端（解析内核无真几何表示），失败不回退折面。
- `aether-lang`：新增 `gear` / `involute_gear`、`helix` / `helical_sweep`、`thread` /
  `metric_thread` 算子；`teeth`/`segments` 走整数参数校验（非整数 → 点名参数的 `Err`），
  旋向 `hand = "right"|"left"|"rh"|"lh"`。DSL 只转发，校验与构建在后端。

## 3. 证据（命令 + 输出 + 数字）

全部 raw 日志在 `docs/evidence/waves/WP-I8/raw/`。环境：cargo 1.99.0，
`CARGO_TARGET_DIR=G:/newcad/target/WP-I8`，`OCCT_ROOT=...occt-8_0_1_rev4...`，`RUST_TEST_THREADS=1`，
全部 `-j 1`。

### 3.1 判据测试（默认 OCCT 构建）

```
cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear -- --nocapture --test-threads=1
→ test result: ok. 5 passed; 0 failed; 0 ignored  (87.01s；clippy 修复后最终树复跑)
```
（`raw/occt_witness_suite.log`）

- **`involute_gear_volume_matches_closed_form` PASS（S3 判据）**：
  - 标准齿轮 m=2 z=20 α=20° b=10：`volume=12261.046199087868`，独立定义级 oracle
    `12261.056996095409`，**相对误差 8.806e-7 ≤ 1e-6**；
  - 带孔齿轮 m=2 z=24 b=8（孔 r=6）：`13298.436538177368` vs `13298.447668205114`，**8.369e-7**；
  - 产品路由（AutoKernel）与直接 OCCT 调用体积一致到 1e-9；
  - **真曲面证据**（test-route `kernel.write_step`；产品 `/api/export/stp` 实测 3,969,535 B，实体计数相同、6 字节 header 差）：STEP 3,969,541 字节，含 `B_SPLINE_CURVE_WITH_KNOTS` **1259** 条（每齿 2 条齿面，
    ≥2z=40 的断言之外的实际计数）、`CIRCLE` **160**、`LINE` **1701**，**不含 `FACETED_BREP`**；
  - 快照 D17 诚实字段：`MANIFOLD_SOLID_BREP` + `degraded:false`。
- **`faceted_flank_polygon_fails_the_criterion` PASS（负向对照）**：历史 4 采样折面齿廓体积
  `12236.462198` vs 定义 `12261.056996`，**相对 2.006e-3**；历史
  `mechanical_features::involute_gear_brep` demo 体积同为 2.006e-3。→ 判据能识别折面冒充真曲面。
- **`helical_solid_volume_matches_screw_closed_form` PASS**：R=20 r=3 pitch=10 turns=3，
  `volume=10651.561437229` vs Pappus 闭式 `10651.564297733`，**相对 2.686e-7**；左旋镜像体积一致
  （1e-9）；STEP 侧面为 ≥96 张直纹 B 样条曲面；螺距 < 截面直径 → 显式 `Err` 点名 `pitch_mm`。
- **`metric_thread_is_real_helix_not_a_plain_cylinder` PASS**：M8×1.25 L=5，
  `volume=208.548362716` vs 朴素 ISO 闭式 `206.798286212`（**相对 8.463e-3**，只断 2e-2 宽带宽），
  相对大径光轴去除 **17.021%** 材料，STEP 含扫掠 B 样条牙面，水密。注意快照 bbox 是 OCCT
  `Bnd_Box` 保守界（`[-0.452751, 5.439730]`），**不是**实体真实 z 范围：主实体网格 2464 个顶点
  z ∈ [0.000000, 5.000000]、0 越界（见 §4.3-2 与审查 rev-i8 §3 B3 的独立产品通道取证）。
- **`involute_gear_rejects_invalid_parameters` PASS**：负模数、3 齿、75° 压力角、吃掉齿根材料的孔、
  吃掉全齿厚的侧隙，各自 `Err` 且点名参数；有效变位齿轮可建（体积打印 9669.896 vs 9669.905，
  相对 8.9e-7，**不参与解禁主张**）。

### 3.2 两构建（默认 / 解析）

```
cargo test -j 1 -p aether-kernel --test wp_i8_gear_analytic -- --test-threads=1   → 2 passed（默认构建）
cargo test -j 1 -p aether-kernel --no-default-features --test wp_i8_gear_analytic → 2 passed（解析构建）
cargo test -j 1 -p aether-kernel --no-default-features --test wp_i8_gear --no-run → exit 0（OCCT 判据在解析构建编译为空目标）
```
（`raw/analytic_default.log`、`raw/analytic_no_default_features.log`、`raw/analytic_gear_compiles_empty.log`）
- 解析后端对三个方法返回 `unsupported by this kernel (contract v3.9 D22 #N)`；历史折面 demo 仍为
  平面面片体（相对 2.006e-3），证明"拒绝 ≠ 折面替身"。

### 3.3 DSL 可达性

```
cargo test -j 1 -p aether-lang --features occt --test wp_i8_gear_dsl -- --nocapture --test-threads=1
→ test result: ok. 4 passed  (683.48s)
```
（`raw/dsl_witness.log`）
- `dsl_exposes_involute_gear`：DSL 齿轮体积 `12261.046199088`（1e-6 内）；
- `dsl_exposes_helical_sweep`：`10651.561437229`（1e-6 内），左右旋同体积（1e-9）；
- `dsl_exposes_metric_thread`：去除 17.0% 光轴材料（真螺纹），体积宽带宽内；
- `dsl_rejects_bad_gear_specifications`：`teeth=20.5` → 点名"whole number"；`teeth=3` → 点名 teeth。
- 注：DSL 求值每步都生成完整快照（含网格+面/边元数据），真齿轮约 250 面 → 该套件 ~11.5 min；
  只在证据采集跑一次，不进快速门。

### 3.4 门禁

```
cargo fmt --all -- --check                                            → exit 0（raw/fmt_check.log）
cargo clippy -j 1 -p aether-kernel-occt --all-targets -- -D warnings  → exit 0（raw/clippy_occt.log）
cargo clippy -j 1 -p aether-kernel -p aether-lang --all-targets --features occt -- -D warnings
                                                                      → exit 0（raw/clippy_kernel_lang.log）
```
（clippy 修复了 gear.rs 的 neg_cmp lint 与 build.rs 的 unused variable；修复后整套判据复跑仍全绿。）
**口径补记（审查 rev-i8 B1）**：以上 clippy 是"受影响 crate + 默认 occt feature"口径；**workspace analytic
clippy**（`--workspace --no-default-features --all-targets -- -D warnings`）曾因本 WP 的
`gear.rs` 中仅被 occt feature 调用的三个参数打包函数而红（Lead W7 `CLIPPY_ANALYTIC=101`，`ALL_GATES=0`）。
该 lint 回归已由 Lead 的 hygiene 提交修复（`gear.rs` 顶部 `#![cfg_attr(not(feature = "occt"), allow(dead_code))]`，
经 `c6e9dbf`/`06efd78` 进 master），审查在修复树上以 W7 原命令复跑 exit 0。

### 3.4b 合并 master 后的复跑（2026-12-07，master tip `018024f`）

本分支合并 master（含 WP-K9 容差体系 `Contract v3.7 D20`、WP-SLIE `v3.8 D21` 的编号占用）后，
契约附录重编号为 **Contract v3.9 D22**（D1–D21 一字未改，两段附录都保留），并复跑全部判据：

```
cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear -- --nocapture --test-threads=1
→ 5 passed / 0 failed（89.19s），m=2 z=20 b=10 rel 8.806e-7，m=2 z=24 b=8 rel 8.369e-7
cargo test -j 1 -p aether-kernel --no-default-features --test wp_i8_gear_analytic → 2 passed
cargo test -j 1 -p aether-lang --features occt --test wp_i8_gear_dsl → 4 passed（683.48s）
cargo fmt --all -- --check → exit 0；cargo clippy ... -D warnings → exit 0（kernel-occt / kernel+lang）
```
（`raw/occt_witness_suite.log`、`raw/analytic_no_default_features.log`、`raw/dsl_witness.log`、
`raw/fmt_check.log`、`raw/clippy_*.log` 均为合并后最终树日志；合并提交 `8465e55`。）

### 3.5 proven-red

见 `proven_red.json`（两段，均为本 worktree、私有 target 下采集）：

1. **编译期红（能力不存在）**：实现文件回退到 base `db36fbc`、两个新文件移出树、判据测试保留，
   `cargo test -p aether-kernel --features occt --test wp_i8_gear --no-run` → exit 101：
   `E0432 unresolved imports InvoluteGearSpec/HelicalSweepSpec/MetricThreadSpec`、
   `E0599 no method involute_gear_solid`、`no variant InvoluteGear`（`raw/proven_red_compile.log`）。
2. **变异红（判据真的能识别折面）**：`flank_samples 24→4`（历史折面采样）后跑判据 → exit 101：
   `relative=8.152e-5 > 1e-6`（`raw/proven_red_mutation.log`）。

### 3.6 Gate-S 草案 + case record

- 草案 `gate_s_cases_draft.json`：6 条 additive 用例（齿轮标准/坏齿数/螺旋/螺纹/变位齿轮支持性/
  解析构建拒绝），**不请求任何仪器扩展**（只用已冻结的 `volume_expect/volume_rel_tol/watertight/
  representation/step_contains/error_text/must_fail`）。
- 变更记录 `docs/evidence/gate_s/case_change_records/WP-I8.json`：additive 新文件、无既有断言/容差改动。
- `tools/gate_s/**` **未改动**。

## 4. 诚实边界（fixed / resolved / not_covered）

### 4.1 `fixed`（本 WP 实际建了什么）

1. **S3 的真几何**：渐开线齿面由真实 B 样条曲线表达（非折面），齿轮/螺旋/螺纹三类真 B-Rep 构造
   从无到有（此前 `mechanical_features::involute_gear_brep` 只是 4 采样折面 demo）。
2. **S3 判据**：`involute_gear_volume_matches_closed_form` 用实现之外的独立数值积分 + 闭式互校作
   oracle，标准齿轮实测 **8.8e-7 ≤ 1e-6**。
3. **真曲面证据**：STEP 实体普查（1259 条 B_SPLINE_CURVE_WITH_KNOTS、160 CIRCLE、无 FACETED_BREP）。
4. **负向对照**：折面齿廓（2.0e-3）不能通过判据，防止"折面冒充真曲面"。
5. **产品可达**：AutoKernel 路由 + 三个 DSL 算子 + 显式参数拒绝。
6. **两构建诚实**：解析构建显式拒绝（不回落折面 demo），OCCT 构建真几何。
7. **契约 v3.9 D22**（纯追加）：输入/真曲面口径/体积判据/实验性螺纹边界/两构建/测量边界披露。

### 4.2 `resolved`（判据层面被解决并已验证）

| 项 | 状态 | 证据 |
|---|---|---|
| `involute_gear_volume_matches_closed_form`（标准齿轮） | resolved：8.806e-7 | §3.1 |
| 同一判据（带孔齿轮） | resolved：8.369e-7 | §3.1 |
| 真曲面（非折面）证据 | resolved：STEP 实体普查 + 折面负向对照 | §3.1 |
| `helical_solid_volume_matches_closed_form`（本 WP 附加判据） | resolved：2.686e-7 | §3.1 |
| 解析构建显式拒绝（两构建） | resolved | §3.2 |

### 4.3 `not_covered`（明确未覆盖，逐条给证据与替代路径）

1. **变位齿轮的产品体积口径（变位/侧隙参数本身已实现，能建真几何）**：本实现最终配置下实测
   rel 8.9e-7，但该数字对"齿面切片数/采样数"敏感（另配置实测 1.8e-6），根因是 OCCT 非自适应
   `BRepGProp` 对多跨度 B 样条修剪面欠积分（同一实体定义级/自适应积分差 1.2e-8）。**不把变位齿
   轮体积写成通过**；S3 解禁只主张标准渐开线齿轮。替代路径：后续把自适应质量属性接入产品体积
   字段（Contract v3.9 D22.4.3 已披露），或由 Gear 专用精确体积通道（Green 定理对构建出的齿廓曲线）
   上报——本 WP 未做，避免跨 WP 改产品测量路径。
2. **螺纹体积口径**：真螺旋螺纹几何已建（STEP 扫掠曲面、去除 17.0% 光轴材料、非光孔），但体积对
   "核心 + 整圈环脊"闭式偏 8.463e-3，根因：切槽构造的端部相位/端面切除未与 ISO 端部约定对齐。
   **不是**"z 端面外溢"：产品快照的 bbox 是 OCCT `Bnd_Box` 保守界（对修剪 B 样条面用极点/保守界），
   主实体网格顶点 z ∈ [0.000000, 5.000000]、0 越界（审查 rev-i8 用产品 HTTP 通道独立取证）；
   真实几何 z∈[0,5]，体积偏差仍真实存在。**不主张螺纹体积判据**；Gate-S 只给
  2e-2 宽带宽 + 真几何证据。替代路径：按 ISO 端部约定定义第一/最后一圈沟槽相位并加端面修整 BOOL，
  之后才有闭式可对。
3. **齿根过渡曲线（trochoid/滚齿齿根圆角）**：本廓为"渐开线 + 径向齿根"的标准简化全齿高廓；
   真实滚齿齿根过渡曲线、根切（z<17 且 x=0 的标准齿轮会有根切）未建模。
4. **斜齿/人字齿/内齿轮/齿条**：未实现（仅直齿外齿轮）。
5. **齿轮修形**（齿顶倒角/修缘/鼓形）、**螺纹牙型细节**（牙底圆弧、公差带/中径配合、锥管螺纹）：
   未实现。
6. **螺旋的"真圆截面"**：螺旋图元截面是正 N 边形（`segments` 参数，默认 96）；面积/体积用多边形
   闭式，对真圆截面有 ~7e-4 的面积极差（文档化，属图元定义而非近似）。弹簧丝（圆丝、垂直螺旋
   切向的截面）与变螺距螺旋未实现。
7. **OCCT 非自适应质量属性的通用边界**：不只齿轮——任何"多跨度 B 样条修剪面"实体都可能被产品
   体积字段欠积分（本 WP 用切片规避齿轮判据）。属跨 WP 测量问题，本 WP 只披露与记账（D22.4.3），
   不改产品测量路径。

## 5. 结论

- **S3 判据 `involute_gear_volume_matches_closed_form` 绿**：标准齿轮相对误差 **8.806e-7 ≤ 1e-6**，
  几何为真渐开线曲面（STEP 1259 条 B 样条曲线、160 圆弧、无 FACETED_BREP），并有折面负向对照
  （2.0e-3）证明判据有效；带孔齿轮同样 ≤1e-6。按 S3 解禁条件（判据绿 + ≤1e-6 + 真曲面）**齿轮部分成立**。
- **螺旋**：真螺旋扫掠体，体积对 Pappus 闭式 **2.686e-7**（本 WP 附加判据）。
- **螺纹**：真螺旋牙几何已建（非光孔），但体积口径 `not_covered`，**不主张**螺纹判据。
- 诚实边界：变位齿轮体积口径、螺纹体积口径、齿根过渡曲线、斜齿/内齿、齿轮修形、真圆截面螺旋、
  产品非自适应质量属性边界，均在 §4.3 逐条列出并给替代路径。
- 后续（Lead/X2）：按本报告与 `proven_red.json` 更新 `docs/CAPABILITY_SCOPE.md` S3 行（本 WP 未改该文件）；
  候选措辞见交接消息。Gate-S 用例待 gate owner 合并 `tools/gate_s/cases/wp_i8_gear.json`。
