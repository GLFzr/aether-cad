# AETHER-CAD 工业成熟度独立审计报告

> 审计对象：`G:\newcad`（独立 git worktree `G:/newcad/.worktrees/audit`，分支 `task/final-audit`，HEAD `0130984`）
> 审计日期：2026-12-03
> 审计人：独立外部审计（无项目上下文，未参与开发）
> 审计方式：**全部数字来自本机实际执行的命令与本审计自己写的探针**，不引用项目自述结论。项目自带的
> `AETHER_CAD_*.md`、`README.md`、`CHANGELOG.md`、`docs/evidence/*` 只作为"被审计的宣称"处理。
> 探针源码见 `audit_harness/`（10 个探针文件 + STEP 统计脚本）。

---

## 0. 审计方法、环境与可复现命令

### 0.1 环境

| 项 | 值 |
|---|---|
| OS | Windows，MSYS2/Git-Bash 外壳 |
| rustc / cargo | **1.99.0**（b940084d7 / 5f94df478），与 `rust-toolchain.toml` 声明一致 |
| Node / pnpm | 项目工作区外部 runtime；`apps/workbench-ui` 用 pnpm 11.28.5 安装成功 |
| 机器约束 | 共享机器，空闲 commit charge 仅 **≈1.34 GB**；`-j 1` 是本审计唯一可用并行度 |

### 0.2 实际执行的命令与结果

```bash
# 1) 格式门
cargo fmt --all -- --check
#    -> exit 0，无输出

# 2) 静态检查门（项目 CI 用默认 profile；本机因内存改用 -j 1 + 关闭 debug info）
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
  cargo clippy -j 1 --workspace --all-targets -- -D warnings
#    -> exit 0；0 warnings；1m00s（依赖已预热）

# 3) 全工作区测试
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
  cargo test -j 1 --workspace --no-fail-fast
#    -> 175 passed; 0 failed; 0 ignored; exit 0; 96 s（测试二进制已预编译）

# 4) 前端
cd apps/workbench-ui && pnpm install --frozen-lockfile   # exit 0, 5.2 s
  pnpm test          # 2 files / 58 tests passed, 17.87 s
  pnpm typecheck     # tsc --noEmit, clean
  pnpm build         # vite build ok, 5.85 s, js 737.98 kB (gzip 201.92 kB), css 13.83 kB
  grep -rIl 'MOCK_' dist/   # 无命中

# 5) 三大总装导出（本审计亲自生成，未使用仓库内任何旧 exports/）
./target/debug/aether-app.exe --build-chassis     tmp/exports/chassis      # exit 0, 32 s, 33 件
./target/debug/aether-app.exe --build-turbofan    tmp/exports/turbofan     # exit 0,  5 s, 26 件
./target/debug/aether-app.exe --build-porsche911  tmp/exports/porsche911   # exit 0,  9 s, 23 件
# 二次重建用于确定性对比： --build-chassis tmp/exports2/chassis（32 s）

# 6) 10 组独立探针（A1–J1，共 60+ 个用例）
#    见 audit_harness/README.md；输出 tmp/probe*_out.log
```

### 0.3 必须声明的偏差

* 本机 `cargo build --workspace --all-targets` 在默认 dev profile（带 debug info）下**链接第 132 个编译单元时失败**：
  `failed to mmap ... libaether_kernel-*.rlib: 页面文件太小 (os error 1455)`。原因是共享机器只剩 1.34 GB commit charge，
  **属环境限制，不计为代码缺陷**。为继续审计，本审计设置 `CARGO_PROFILE_DEV_DEBUG=0` 关闭 debug info 后构建成功（约 4–6 min，-j 1）。
  因此上面 clippy / test 的结果是在"无调试信息"的 profile 下取得的；`debug-assertions` / `overflow-checks` 仍开启
  （Cargo 的 `debug=0` 只影响符号），语义不变，但与项目 CI 的 profile 不完全相同。
* CATIA V5 实机在本机有进程（`CNEXT`），但本审计**没有**驱动项目的 CATIA COM 脚本重跑（见 §8）。项目自报的
  CATIA 体积门禁 JSON（`docs/evidence/catia_volume_baselines_prefix.json`）是 2026-12-02 的旧产物，本审计未采信。

---

## 1. 结论（一段话）

**不是成熟工业软件。** AETHER-CAD 是一个**真实存在、能跑、结构干净、部分算法确实精确**的原型系统：9 个 crate、
5.86 万行 Rust、真实的 AP242 STEP 写出、真实的 HTTP/二进制网格链路、能在浏览器里显示真实内核几何的 React 工作台，
以及一条被本审计用独立探针验证过 1e-14 级精度的"解析特例"布尔路径。但它离"一家工程公司能采用"的距离不是"打磨不够"，
而是**内核能力边界本身**：没有曲面建模（无球/锥/环面图元、无 NURBS 输入、无 NURBS-NURBS 求交），圆角是 2 段折面，
抽壳件导出到 STEP 时会把**未抽壳的原始实体**写进文件（体积错 8 倍，且文件仍标注合法的 `MANIFOLD_SOLID_BREP`），
干涉检测对"两平板叠 1 mm / 深 50 mm 互相穿入"这种最常见的干涉**完全沉默**（本审计实测），
没有尺寸标注/PMI/图纸，40 个顺序孔要 39 秒、200 个孔在 8.7 分钟 CPU 后仍未算完。
有几个点是真本事，必须记功：**导出侧确实会写 AP242 的 `MANIFOLD_SOLID_BREP` + 真 `PCURVE`/`SEAM_CURVE`/解析曲面/
`B_SPLINE_SURFACE_WITH_KNOTS`**（82 件里 70 件带曲面实体、75 件精确 B-Rep）；**解析特例的体积精度是 1e-14 级**；
**重建是跨进程字节级确定的**（82/82 个零件 STEP md5 相同）。这些不是包装，是实打实的工程。
它的真实定位是 **TRL 4–5 的技术演示 + 一个小众可用的"参数化棱柱零件建模 + STEP 导出"工具**，
而不是 Siemens NX / CATIA / SolidWorks 那个类别的软件。

---

## 2. 系统实际是什么（从代码读出来的，不是从 README）

### 2.1 规模

| 项 | 实测 |
|---|---|
| Rust 源码 | **58,642 行 / 80 个 .rs 文件**（`find . -name '*.rs' -not -path './target/*'`） |
| 前端 TS/TSX | **4,332 行 / 16 个文件**（`apps/workbench-ui/src`） |
| Python（CATIA COM 审计脚本） | 2,155 行 / 7 个脚本 |
| crate | 9 个；`cargo` 依赖 76 个（`nalgebra`、`wgpu 30`、`naga`、`rayon`、`png`…） |
| 内核核心 | `aether-kernel` 28,184 行（最大单文件 `exact_boolean.rs` 5,592 行） |
| 测试 | 30 个测试二进制；175 个用例；0 失败 |

规模参照：一个能用的工业 B-Rep 内核（OCCT）量级是 150 万行以上，Parasolid 数倍于此。**5.86 万行不可能覆盖
一个工业内核的几何与鲁棒性空间**——这不是风格判断，是后面所有实测缺陷的结构性原因。

### 2.2 crate 分层（依赖图是干净的 DAG，这一点项目做得对）

```
aether-contracts (438 行，零依赖)      契约：GeometryKernelTrait、语义选择器、快照/诊断 schema
      ↑
aether-math (1,877)                    NURBS 求值/导矢/曲率、单位、2D 草图 LM+SVD 求解
      ↑
aether-kernel (28,184)                 双表示内核：ExactManifoldSolidBRep（解析/NURBS 精确）
                                       + BRepSolid（三角网格 + 解析面 tag）；BSP 布尔、解析特例布尔、
                                       旋转/扫掠/放样、圆角/倒角/抽壳（healing.rs）、HLR、STEP/IGES/STL/3MF、SDF
      ↑
aether-assembly (3,948)                配合求解（Gauss–Seidel SE(3)）、干涉、曲柄滑块、体素 FEA、DFM、钣金/管路
      ↑
aether-lang (2,679)                    `.aether` DSL：词法/语法/AST/增量求值器/双向改写器
      ↑
aether-render (2,582)                  CPU 光栅多视图 + wgpu 离屏示例 + WGSL 校验
      ↑
aether-mcp (4,718)                     JSON-RPC MCP 服务器（24 工具）+ honesty 信封 + 剖面/曲面/标准件
      ↑
aether-app (13,329)                    CLI（--build-* / --serve / --mcp-stdio）、HTTP+64B 二进制网格 IPC、
                                       三个硬编码总装生成器（chassis/porsche911/turbofan）、位姿导出
aether-decompiler (887)                AAG 特征识别 → DSL
```

### 2.3 内核的真实形态（关键，决定一切）

内核是"**两套表示并存**"：

* `BRepSolid`：顶点 + 面（每面带 `AnalyticalSurface` 标签和三角剖分）+ 边 + `volume_mm3` + `is_watertight`。
  **渲染、IPC、干涉、质量属性、水密性判定用的都是这一套（三角网格）**。
* `Option<ExactManifoldSolidBRep>`：Solid/Face/Loop/CoEdge/Edge/Vertex 六层拓扑 + 6 类解析曲面
  （Plane/Cylinder/Cone/Sphere/Torus/BSpline）+ 4 类解析曲线；STEP 导出优先用这一套。

两者会**不一致**：例如 `create_cylinder(r=12,h=50)` 的 `volume_mm3` 是解析值 `πr²h`（精确），
但同一个实体的三角网格是 **固定 40 边形**（`make_cylinder_brep` 里 `let segs = 40usize;`），
本审计实测网格体积比解析值低 **0.4107%**。`exact_features.rs:38` 里对旋转体同样写死
`segs = ((总角/2π)*40).round().max(8)`——**圆的分段数固定 40，与半径无关，没有弦高容差**。
这意味着绝对几何偏差随特征尺寸线性增长：r=12 mm 的孔弦高 0.037 mm，r=500 mm 的孔弦高 1.54 mm。

布尔运算的路径：`boolean_op()` 先尝试 `boolean_exact_brep()`（`(base.exact_brep, tool.exact_brep)` 都存在才尝试），
成功且"水密且体积>1e-6"就用精确结果，否则**静默回退**到多面体 BSP（`boolean_brep`）。
API **没有任何字段告诉调用方"这个实体是精确的还是折面的"**——`BRepSolid` 只有 `exact_brep: Option<...>`，
`None` 是唯一线索，而"精确结果"本身也可能是平面-only 的多面体（`coalesce_solid_to_exact_brep` 只做共面聚类）。

"精确"路径并不通用，是**一堆针对具体特征的专用例程**：

* `analytic_pair_intersection` 只覆盖 平面/平面、平面/圆柱、平面/圆锥、平面/球、**同轴**圆柱/圆锥配对；
* 圆柱-圆柱（非共轴）、球-圆柱、环面、NURBS 一律落到数值追踪 `general_ssi_intersection`，或被裁剪回退；
* `subtract_cylinder_from_exact_brep` / `try_cross_cylinder_exact_trim` / `is_cylinder_inside_box_faces` 是
  "圆柱在盒面内"这类特例的专用代码。
* 提交历史里 `Revert "feat(kernel): T13d true rolling-ball fillet ..."`（`9524aff`）说明**真正的滚球圆角被回退了**；
  现在的圆角仍是 `healing.rs:226` 的 `let arc_steps = if is_fillet { 2usize } else { 1usize };`——**2 段折面**。

### 2.4 三个"总装"是什么

`crates/aether-app/src/{chassis,porsche911,turbofan_engine}.rs` 是三个**硬编码的零件生成器**（3,204 + 1,730 + 1,903 行），
用内核特例 + 批量布尔拼出 82 个零件，再用 `StepPart21Writer::compile_assembly_to_stp_string` 导出一个统一装配 STEP
（NAUO 实例）。`ChassisSpec`/`PorscheSpec`/`TurbofanSpec` 已把一部分尺寸参数化（ChassisSpec 16 个字段），
但 `chassis.rs` 里仍有 **1,573 个浮点字面量**（3,204 行代码）——即约一半尺寸仍是硬编码。
这三个总装是**演示资产**，不是"用户能建的装配"：CLI 没有"打开/导入/编辑任意模型"的入口。

### 2.5 用户面

* **CLI**（`src/main.rs`，254 行）：只有 4 个行为——`--mcp-stdio`、`--serve <port>`、`--build-{chassis,turbofan,porsche911} [dir]`，
  其余参数一律落到"打印样例"。**不能导入 STEP、不能导出图纸、不能打开 .aether 文件**。
* **HTTP 服务器**（`src/server.rs`，949 行）：本审计实测可用：`GET /api/health` → `{"kernel":"AETHER-KERNEL-L6","status":"ok"}`；
  `POST /api/evaluate` 返回参数表 + 逐步快照 + 真实网格；`GET /api/snapshot/0/binary` 返回 64 字节头 + 网格数组；
  `POST /api/export/step` 返回 26 KB 的真实 AP242 STEP；`/api/anchors`、`/api/mcp` 存在。错误处理诚实
  （DSL 语法错返回 `"Syntax error at 1:1: ... (suggestion: Expected @param, param, sketch, surface, or let statement.)"`），
  但 HTTP 状态码仍是 200。
* **MCP**：24 个工具，全部带 `tool/supported/status/source` 信封（`honesty.rs`）。空参数调用时 **20 个返回
  `supported:false` 并说明缺什么**，4 个能直接返回（`inspect_ast_and_params`、`get_spatial_anchors`、
  `audit_geometry_health` 等）。这是真实的工程改进——比"假装算出来"好得多。
* **Web 工作台**：Vite + React 19 + three.js + zustand，4,332 行；`VITE_USE_MOCK` 是**显式 opt-in**，生产包内无 `MOCK_`
  字符串（本审计实测）；`backendClient.ts` 真实调用上述 HTTP 端点。构建、类型检查、58 个 vitest 用例全绿。
* **DSL**：`@param` + `param` + `sketch` + `let name = op(...) |> op(...)`；实测支持
  `box/cylinder/extrude/revolve/sweep/loft_g3/fillet/chamfer/shell/drill_hole/hole_wizard/counterbore/
  boolean_union|subtract|intersect/linear_pattern/pattern_circular/mirror/rib/route_tube_ybc`。

---

## 3. 已验证能力矩阵

状态定义：**works** = 本审计实测正确且可用于该场景；**works-with-caveats** = 能出结果但语义/精度/导出有已知代价；
**absent** = 无此能力或无用户可达路径；**broken** = 本审计实测错误或静默失效。
命令列写的是复现该结论的探针/命令（探针源码见 `audit_harness/`）。

### 3.1 建模图元与特征

| 能力 | 状态 | 证据（探针 / 实测） |
|---|---|---|
| Box、多边形拉伸（含拔模角参数） | works | A1：100×80×50 box 体积 400000，误差 0.0% |
| 圆柱 | works | A2：体积解析精确；但网格 0.4107% 偏低（40 边形） |
| 旋转体（revolve，任意角） | works | A17：梯形轮廓 360° → 体积 50265.4824（解析 50265.4825），面为 `cone:1/cylinder:1/plane:2`，**精确**；D7：90° 旋转精确 |
| 扫掠（沿折线路径） | works | A18：体积 6535.53，水密 |
| 放样（多截面） | works-with-caveats | A18：10×10→20×20 放样体积 4666.67，水密；但 `loft_sections` 输入是 **折线截面**，非 NURBS 控制网 |
| 球 / 锥 / 环面**图元** | **absent** | C10：`GeometryKernelTrait` 只有 14 个方法，无 sphere/cone/torus 构造；只能靠 revolve 拼 |
| 圆角（凸直边） | **broken** | A7/C1：r=5 圆角实为 **2 段折面**，切除量 732.233 mm³ vs 真圆角 536.505 mm³（**+36.5%**），弦面偏差 0.381 mm（r=40 时 3.045 mm）；整件降级为 `FACETED_BREP`（34 个平面） |
| 圆角（凹边 / 孔口） | **broken（静默 no-op）** | D5：选孔口凹环边 1 条 → 体积/面数**完全不变**、`warning: null`、返回 `Ok` |
| 圆角半径超限 | works-with-caveats | 代码有二分退化 + `SelfHealingWarningContract`（`healing.rs:27-53`）；但本审计的 r=40/50 mm 盒棱案例落在"安全"范围内未触发，无法验证触发时的行为 |
| 倒角 | works | C2：5 mm 倒角切除 12500 mm³（解析 12500），STEP 往返精确，`MANIFOLD_SOLID_BREP` |
| 抽壳（体积） | works | A10：100×80×50 抽壳 2 mm 开顶 → 49792 mm³，与解析 49792 一致（探针初版解析算错，已更正） |
| 抽壳（导出） | **broken** | A10/C3：抽壳结果 `exact_brep` 被**替换成原始实体的 exact_brep**（`tessellator.rs:327-329`），STEP 导出写的是**未抽壳的原体**：盒件导出体积 400000（正确应 49792，**8.03×**）；圆柱抽壳导出 301593（正确 56213，**5.37×**） |
| 孔（通孔/盲孔，Z 轴） | works | A3/A11：100×80×50 − r12 通孔 → 377380.5329（解析同值，1.5e-14%）；STEP 含 1 `CYLINDRICAL_SURFACE`、4 `CIRCLE`、30 `PCURVE`、`MANIFOLD_SOLID_BREP` |
| 孔（X 轴/水平） | works | A4/B3：354761.0658（1.6e-14%）；STEP 仍 1 圆柱面 + 4 圆，往返误差 4.2e-8% |
| 锪孔（同轴两段孔） | works | E4/F1：234470.7969，与更正后的解析值一致（误差 ≈1e-11 相对） |
| 同轴环（圆柱−圆柱） | works | B2：329867.2286（7e-14%）；STEP 2 圆柱面 + `MANIFOLD`，往返精确 |
| 型腔（平移盒减法） | works | D1：391000（0.0%），STEP `MANIFOLD`，往返 0.0% |
| 斜置楔形槽（三角棱柱减） | works | D4：390000（1.5e-14%），STEP `MANIFOLD` |
| 型腔穿过孔壁 | **broken（导出）** | E3/F2/G1：进程内体积正确（369511.506，5.7e-8%）；但 **STEP 导出→重解析后体积 375478.089，+1.6147%**；进程内网格 370354 vs 重解析网格 375478 → 文件描述的实体确实不同 |
| 两非共轴圆柱相贯（T 型接头） | works-with-caveats | A6：207891.13 vs 解析 208660.75（**−0.369%**），水密但**无 `exact_brep`** → 导出必为 `FACETED_BREP` |
| 圆周阵列 / 线性阵列 | works-with-caveats | DSL `pattern_circular/linear_pattern` 存在，实现为 N 次布尔并集（精度随布尔退化） |
| 镜像 | works-with-caveats | A19：镜像后 `exact_brep` 丢失（`mirror_brep_solid` 不迁移 exact_brep），STEP 变 `FACETED_BREP`；体积保留 |
| 螺纹 | **absent**（用户可达） | E5：只有硬编码 `mechanical_features::hex_bolt_threaded_brep`，无 thread/helix 操作 |
| NURBS 曲面建模（用户可达） | **absent** | C10：`GeometryKernelTrait` 无 NURBS/控制网输入；`class_a_surf` 只在内部把 B-spline 薄板加厚成实体 |
| 通用 NURBS-NURBS 布尔 | **absent** | `exact_boolean.rs` 无此类路径；回退多面体 |

### 3.2 交换格式 / 互操作

| 能力 | 状态 | 证据 |
|---|---|---|
| STEP AP242 写出（解析 B-Rep） | works | 本审计生成 82 件：**75 件 `MANIFOLD_SOLID_BREP` / 7 件 `FACETED_BREP`**；含 `PCURVE`(10,968)/`SURFACE_CURVE`/`SEAM_CURVE`/`CYLINDRICAL_SURFACE`(247)/`B_SPLINE_SURFACE_WITH_KNOTS`；AP242 schema 头正确 |
| STEP 分析面类型 | works | 82 件中 **70 件含曲面实体**（解析面或 B-spline），5 件全平面（`31_Brake_Caliper_Monoblock`、`01_Chassis_Monocoque`、`22_Flat6_Boxer_Engine`、两个渐开线齿轮）；**21 件含真 `B_SPLINE_SURFACE_WITH_KNOTS`**（保时捷覆盖件/灯条/座椅/弹簧 14 件、涡扇转子与叶片 6 件、底盘螺旋弹簧 1 件）；`15_HPT_Rotor_Stage_Inconel` 45 面含 1 圆柱 + 14 B-spline；`21_Involute_Pinion_Gear_18T` 268 面**全为 PLANE**（渐开线用平面段逼近） |
| STEP 折面回退**诚实标注** | works | 7 件折面件确实写 `FACETED_BREP` + `POLY_LOOP`（`15_Steering_Rack_Housing` 7,600 个 `POLY_LOOP`、`13_Combustor_Liner_Perforated` 13,166 个），下游可检测 |
| STEP 写出**不会误标** | **部分 broken** | 抽壳件（A10/C3）与"型腔穿孔"件（E3）都是 `MANIFOLD_SOLID_BREP`，但前者几何错误、后者往返不稳定；**下游无法从实体类型发现** |
| 世界位姿保留 | works | E1：`translate_solid(2500,-1300,400)` 后导出，STEP `CARTESIAN_POINT` 最大 x = 2510（内核 bbox 2500..2510），位姿未丢 |
| 统一装配 STEP | works | 本审计生成：chassis 14.74 MB / 73 NAUO；turbofan 15.94 MB / 104；porsche911 3.30 MB / 37（共 214 实例），AP242 |
| STEP 读入（自身子集） | works-with-caveats | `StepPart21Parser` 可读回自身文件；A11/A12 往返体积误差 2.4e-8% / 1.2e-14%；但 E3 类几何往返 +1.61% |
| STEP 读入（第三方/CLI/UI） | **absent** | CLI 无 import 命令；UI 无 import；未测试任何第三方 STEP |
| IGES 写出 | **absent（对实体）** | B10：`Iges53Exporter` 只有 type 126/128 写出、无裁剪（type 144 存在但导出路径未用）；MCP 对解析体诚实地返回 `igs: null` + 原因 |
| DXF 三视图 | works-with-caveats | B4：100×80 板 + 4×r6 孔 → 96 条 `LINE` + 4 个 `CIRCLE`；**无 `DIMENSION`、无 `TEXT`、无图框/标题栏**；3 个视图固定偏移，非投影对正 |
| DXF 曲线正确性 | **broken（曲面边丢失）** | `hlr_drafting.rs:66` 只用 `e.start`→`e.end` 画边；圆边起点=终点 → 零长度被丢弃；只有 Z 轴圆柱在 DXF 里被硬编码补回 `CIRCLE`（`hlr_drafting.rs:295-310`），X 轴孔的圆在正视图缺失 |
| SVG 三视图 | works-with-caveats | B4：10,661 B，但 `<circle>`/`<path>` 计数 **0** —— 全是折线 |
| 消隐（HLR） | works-with-caveats | B5：带盲槽的盒子俯视图 22 段（可见 14 / 隐藏 8），DXF 有 `HIDDEN_DASHED` 层；算法是 2D 切断 + 中点射线 QI，真实但只对拓扑边 |
| STL / 3MF | works | B9：STL 36,686 B、3MF 存在（base64） |
| 尺寸 / 公差 / GD&T / PMI | **absent** | `hlr_drafting.rs` 无任何 dimension API；C6：STEP 里 `DATUM_FEATURE`/`GEOMETRIC_TOLERANCE` 计数 0；`StepPmiAnnotation` 结构存在、STEP writer 有分支，但**没有任何代码给实体填 PMI**（`pmi_annotations` 在所有生成路径上为 0） |

### 3.3 装配 / 验证

| 能力 | 状态 | 证据 |
|---|---|---|
| 配合求解（3 件链） | works | H3：底座+两件堆叠、2 条平面距离配合 → 16 次迭代收敛、残差 7.6e-4 mm，最终 z=14.9996 / 24.9996（目标 15 / 25） |
| 矛盾配合报告 | works-with-caveats | H4：两条冲突距离配合 → `converged:false`、残差 3.0 mm、给出 reason；但 `over_constrained:false`（未识别为约束冲突） |
| 200 件配合链 | caveat | H5：200 件/199 配合，求解 1.6 ms（纯解析投影），200 次迭代后 `converged:false` 残差 8.0 mm；本审计的约束符号约定可能与求解器语义不完全一致，**归因不确定** |
| 干涉检测（角部穿透） | works | I1：10 mm 三轴重叠的盒子 → 检出深度 10.0；旋转 45° 角部重叠 → 检出 |
| 干涉检测（平行面/厚板互穿） | **broken** | I1：两个 100 mm 立方体沿 x **重叠 1 mm** → **0 检出**；沿 y 重叠 1 mm → 0 检出；**重叠 50 mm（50 mm 立方体互穿）→ 0 检出**；0.5 mm 间隙 → 0 检出（正确）。原因：`mates.rs:606-619` 对有三角网格的零件只判 `meshes_strictly_intersect`（严格穿刺）或 `containment_depth`（整件包含），轴向对齐的平行面互穿两者都不满足 |
| 曲柄滑块 + 障碍扫掠 | works | H6：360 步扫掠，行程 80 mm，路径上的障碍物触发 74 次 clash，`min_clearance=0` |
| BOM | works | `generate_bom()` 存在并按其自身测试使用 |
| 体素 FEA | not tested（能力存在） | `fea_lite.rs` 978 行；本审计未做收敛性/正确性验证 |

### 3.4 用户面

| 能力 | 状态 | 证据 |
|---|---|---|
| CLI 建三大总装 | works | 32 s / 5 s / 9 s，82 件全部 exit 0，`watertight=true` |
| CLI 通用建模/导入/图纸 | **absent** | `main.rs` 只有 4 条路径 |
| HTTP 内核服务 | works | 上表 0.2 节实测 |
| 64 字节二进制网格 IPC | works | `/api/snapshot/0/binary` 返回 1,600 B（头 + 数组），头部 `#[repr(C)]` 64B 断言 |
| MCP 24 工具 | works-with-caveats | 24/24 有信封；空参调用 20 个 `supported:false`（诚实拒绝）；`aether_export_manufacturing_bundle` 输出 STP/SVG/DXF/STL，IGS 诚实置 null |
| DSL 参数驱动重建 | works | C7：同一份源码把 `length` 100→150 mm，体积 377380.53 → 577380.53，精确 |
| DSL 增量缓存 | **broken（宣称 vs 实测）** | C8：只改一个参数，第二次求值 `cache_hits=0`、`kernel_calls=2` —— 全量重建 |
| DSL 控制流/函数 | **absent** | B6：`if` 被拒（"Unexpected character '>'"）、`for` 被拒、`fn` 被拒、比较表达式被拒 |
| DSL 跨 let 串接 | **absent** | B6：`let blank = box(...); let part = blank |> drill_hole(...)` → `"Unsupported AetherScript pipeline operation 'blank'"`；D6 同因失败。只能用 `boolean_subtract(base=a, tool=b)` 形式的**具名参数引用** |
| DSL `export_stp` | **broken（静默 no-op）** | B7：`|> export_stp(part_name="AuditPart")` 解析成功、求值 2 步、**不创建任何文件、无错误**；`unfold_dxf` 同样直接返回 base |
| Web 工作台 | works | 58/58 vitest，tsc 干净，vite build 成功，生产包含真实后端客户端、无 mock 泄漏 |
| 渲染 | not tested | `aether-render` 有 CPU 光栅 + `gpu_offscreen.rs`(1,638 行)；本审计未评判画面质量 |

### 3.5 鲁棒性 / 数值

| 能力 | 状态 | 证据 |
|---|---|---|
| 相切（不重叠）布尔 | works | A14：圆柱外切 y=0 面做减法 → 体积 399999.9999，水密，无异常 |
| 零壁厚（共面接触做减法） | works | A15：第二个盒子贴在 y=80 面 → 体积不变，水密 |
| 自交轮廓拉伸 | **broken（静默接受）** | A16：领结形多边形 → `Ok`，体积 0.0，`is_watertight=false`，仅 stderr 打一行 `Watertight warning`；C9：这种非法实体照样导出 `MANIFOLD_SOLID_BREP`（6 平面，体积 ~0） |
| 确定性（同进程重复） | works | A13：同一特征序列两次构建，STEP 字节完全相同（25,898 B） |
| 确定性（跨进程） | works | 两次独立进程重建 chassis：**82 个零件的 STEP 全部 md5 相同**；只有 manifest 的 `build_ms` 计时字段不同 |
| 容差随尺度 | caveat | A5：体积误差在 1×/10×/100× 下都是 ~1e-14（因为体积用了缩放无关的解析式）；但**网格几何偏差随尺寸线性增大**（固定 40 段/整圆） |
| 布尔性能 | **broken（工业尺度）** | B1：N=5/10/20/40 顺序打孔，单次布尔 **14.9 / 36.9 / 164.2 / 982.5 ms**（超线性）；40 个孔合计 **39.3 s**；A20 的 200 孔版本在累计 **523 s CPU** 后仍处于运行状态，被本审计终止（未打印最终完成数，但从 40 孔的 982 ms/孔外推，每孔已进入秒级） |

---

## 4. 实测数字

### 4.1 精度（体积 vs 解析解）

| 用例 | 解析体积 mm³ | 内核报告 mm³ | 误差 | 备注 |
|---|---|---|---|---|
| 盒 100×80×50 | 400,000 | 400,000 | 0.0 | 精确 |
| 圆柱 r12 h50 | 22,619.4671 | 22,619.4671 | 0.0 | 报告值精确；**网格** 22,526.563（−0.4107%，40 边形） |
| 盒 − Z 通孔 r12 | 377,380.5329 | 377,380.5329 | 1.5e-14 % | STEP 往返 2.36e-8 % |
| 盒 − X 通孔 r12 | 354,761.0658 | 354,761.0658 | 1.6e-14 % | STEP 往返 4.2e-8 % |
| 圆柱 − 同轴圆柱（环） | 329,867.2286 | 329,867.2286 | 7.1e-14 % | STEP 往返 7e-8 % |
| 盒 − 平移盒型腔 | 391,000 | 391,000 | 0.0 | STEP 往返 0.0 |
| 盒 − 三角楔槽 | 390,000 | 390,000 | 1.5e-14 % | |
| 盒 − 锪孔（r6 通 + r11×8） | 234,470.7969 | 234,470.7969 | ≈1e-11 相对 | 探针初版解析算错，已更正 |
| 盒 − 孔 − 型腔（型腔切进孔壁） | 369,511.5062 | 369,511.5060 | 5.7e-8 % | **STEP 重解析 375,478.089（+1.6147%）** |
| 两相互垂直圆柱并集 | 208,660.7456 | 207,891.1261 | **−0.3688 %** | 无 exact_brep，导出必折面 |
| 梯形旋转体 360° | 50,265.4825 | 50,265.4825 | 0.0 | 面为 cone/cylinder/plane |
| 抽壳盒（2 mm 开顶） | 49,792 | 49,792 | 0.0 | **STEP 重解析 400,000（+703%）** |
| 盒 + r5 圆角（一条棱） | 399,463.4954（真圆角） | 399,267.7670（=2 折面） | **−0.0490 %**（切除量 +36.48%） | 折面弦偏差 0.381 mm |

### 4.2 容差制度（本审计的定性判断，附数字）

* 内核对"解析特例"给的是**机器精度级**的精确结果（1e-14），这一点超出一般玩具内核。
* 但一旦离开特例，误差立刻跳到**千分之几**（−0.369%），且这个误差没有任何运行时提示。
* **网格没有弦高容差**：整圆固定 40 段（`make_cylinder_brep: segs=40`、`exact_features.rs:38` 同）。
  绝对偏差 = `r·(1−cos(π/40))` = 0.00308·r：r=12 mm → 0.037 mm；r=100 mm → 0.31 mm；r=500 mm → 1.54 mm。
  唯一的例外是 `EXACT_TESSELLATION_CHORD_TOL_MM = 0.05`（`exact_tessellator.rs:1026`），但它只用于
  **干涉检测前的"弦细化"**（`chord_refined_tessellation`），不用于 UI/IPC/STL/3MF 的网格。
  对工业含义：H7 配合公差 0.021 mm 小于 r=12 孔的网格偏差 0.037 mm。
* **拓扑容差**：顶点焊接 1e-4 mm（`VERTEX_WELD_TOL_MM` 量级）、平面聚类 1e-4 mm、`AABB_TOUCH_EPS=1e-4 mm`。
  没有全局 tolerance model（`ShapeTolerance`/`ToleranceManager` 之类），也没有"容差传播/继承"。

### 4.3 性能（本机、单线程、dev profile + opt-level 2 for geometry crates）

| 场景 | 实测 |
|---|---|
| 单次解析布尔（盒−垂直孔，首次） | 4.9 ms |
| 顺序打孔 N=5 / 10 / 20 / 40 | 0.074 / 0.37 / 3.28 / **39.3 s**（14.9→982 ms/次，超线性） |
| 200 孔 | 累计 **523 s CPU** 时仍在运行，被本审计终止（未打印完成数；按 40 孔的 982 ms/孔外推已进入秒级） |
| 三大总装导出 | chassis 33 件 **32 s**；turbofan 26 件 **5 s**；porsche911 23 件 **9 s** |
| 200 件配合链求解 | 1.6 ms（纯解析投影；未收敛） |
| 曲柄滑块 360 步扫掠 | 0.024 ms |
| 前端 vitest 58 用例 | 17.87 s（其中 environment 15.82 s） |
| 冷编译全部测试二进制 | 约 4–6 min（-j1，关闭 debug info） |

工业参照：NX/SolidWorks 在 200 孔板上做特征重建是秒级，且是**一次草图 200 圆**而不是 200 次布尔。
本系统 `pattern_circular` 的实现就是 N 次布尔并集（`evaluator.rs`），所以"20 孔的圆周阵列"已经要 ~3 s。

### 4.4 确定性

* 同进程：同一模型两次构建 STEP **字节相同**。
* 跨进程：chassis 全量重建，**82/82 个零件 STEP md5 相同**；assembly manifest 只有 `build_ms` 计时字段不同。
* 结论：**几何输出是可复现的**。这是本项目最扎实的工程属性之一（提交历史里 `d21e4ca`/`387b7b8` 确实在修确定性）。

### 4.5 规模

* 自报 82 件（33+26+23）本审计复现一致；统一装配 214 个实例（73+104+37）。
* 82 件中 75 件 `MANIFOLD_SOLID_BREP`、7 件 `FACETED_BREP`（8.5%）。
* 7 件折面件：`15_Steering_Rack_Housing`、`33_M12_Suspension_Bolt`、`02_Fan_Hub_Disk_Slotted`、
  `13_Combustor_Liner_Perforated`、`26_M16_Hex_Bolt_Threaded`、`15_Aero_Side_Mirror`、`21_Brake_Caliper_6Piston`。
* **注意：项目 README/CHANGELOG 自报"57 MANIFOLD + 25 FACETED"，本审计在当前 HEAD 上实测为 75+7。**
  两边不一致，说明这些文档与代码已经脱节（见 §5 P2-12）。

---

## 5. 破的地方（按工业后果排序，含复现步骤）

### P0-1 抽壳零件导出 STEP 时写出未抽壳的原体（静默、体积错 8 倍）

**证据**：A10 `A10_shell_step_export`、C3 `C3_shell_step_cylinder`、`G1`。
**并且这条路是用户可达的**（J1）：用文档里的 DSL 写

```
param wall = 2.0mm;
let part = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm) |> shell(open_faces = faces(normal ~ +Z), thickness = wall);
```

经 `IncrementalDagEvaluator`（HTTP `/api/evaluate` 与 MCP `aether_apply_code_patch` 走的就是这条）求值后：
进程内体积 **49792.0000**（与解析值 49792 一致）；同一条路径导出的 STEP 重解析回来是
**399999.9999，比值 8.0334**，实体类型 `MANIFOLD_SOLID_BREP`。
**复现**：

```rust
let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
let open = SemanticSelectorContract { domain: Faces,
    predicate: AxisExtreme { axis: [0,0,1], top_k: 1 } };
let h = k.apply_shell(b, &open, 2.0, "shell").unwrap();
let s = k.get_solid(h).unwrap();
println!("{}", s.solid.volume_mm3);            // 49792.0  正确
let mut w = StepPart21Writer::new(false);
let stp = w.compile_brep_solid_to_stp_string(&s.solid);
// 解析回来 → 400000.0  （未抽壳的 box）
```

**根因（代码级）**：`tessellator.rs:326-329`

```rust
let mut solid = apply_shell_with_self_healing(...)?;
if solid.exact_brep.is_none() {
    solid.exact_brep = base_st.solid.exact_brep.clone();   // ← 把"抽壳前"的精确 B-Rep 贴上去
}
```

`healing.rs` 的抽壳路径从不给结果设置 `exact_brep`，于是这里**必然**执行；而 `step_io.rs:531`
的 `try_extract_exact_brep` 优先用 `solid.exact_brep`，于是导出的是原始实体。
**工业后果**：抽壳是最常见的特征之一（壳体、罩盖、箱体）。导出文件语法合法、类型标为 `MANIFOLD_SOLID_BREP`，
体积是错的 8 倍，**下游 CAE/CNC/质量称重无法从文件本身发现**。这是本审计发现的最严重缺陷。

### P0-2 干涉检测对最常见的干涉形态完全沉默

**证据**：探针 I1（9 个用例）+ H1。
**复现**：两个 100×100×100 的轴对齐盒子（各带三角网格），B 平移 +99 mm：

| 用例 | 真实干涉 | 检出 |
|---|---|---|
| 沿 x 重叠 1 mm（平板叠合） | 1 mm | **0** |
| 沿 y 重叠 1 mm | 1 mm | **0** |
| 三轴各重叠 50 mm（大面积互穿） | 50 mm | **0** |
| 三轴各重叠 10 mm（角部） | 10 mm | 10.0 ✓ |
| 旋转 45° 角部 | 有 | 10.0 ✓ |
| 间隙 0.5 mm | 无 | 0 ✓ |

**根因**：`mates.rs:605-619`：对有网格的零件，只有 `meshes_strictly_intersect`（边穿过三角形内部）或
`containment_depth`（整件被包含）才判为干涉。两块平行板互穿时，所有面要么平行、要么只在共享边界线接触，
两个判据都不成立 → 静默放过。
**工业后果**：装配验证是该类软件的核心价值。`--build-chassis` 打印的 `clashes=0`、`porsche992_body_fit clashes=0`
在"平板/梁/支架互穿"这个主导形态上**不构成证据**。本审计无法确认这 0 是"真的没干涉"还是"检测不到"——
但可以确定：这个检测器对 1 mm 和 50 mm 的平板互穿都返回 0，所以那两处 0 的证明力接近于零。

### P0-3 圆角不是圆角：2 段折面，且凹边圆角静默不生效

**证据**：A7、C1、D5；代码 `healing.rs:226` `let arc_steps = if is_fillet { 2usize } else { 1usize };`。
**复现**：

```rust
let (h, warn) = k.apply_fillet(b, &one_edge_selector, 5.0, "fillet")?;
// 体积切除 732.233，真圆角应为 536.505（+36.48%）；新增面是 2 个 PLANE；导出 FACETED_BREP
// 对孔口凹环边：体积、面数完全不变，warn=None，返回 Ok
```

**工业后果**：圆角是应力集中/铸造/注塑/加工的基本要求。2 段折面意味着：CAD 上看着有圆角、STEP 里是折面、
下游拿不到 R 半径、FEA 网格会因此产生伪应力集中；r=40 mm 时表面偏差 3.05 mm。凹边圆角（内圆角、孔口倒圆）
是**静默 no-op**——用户以为加了，其实没有。

### P1-4 顺序布尔性能比工业需求低 2–3 个数量级

**证据**：B1 / A20。
40 个孔 = 39.3 s；200 孔 >8.7 min CPU 未完成。单次布尔从 14.9 ms 涨到 982 ms（N 从 5 到 40，**每孔成本 ×66**，
超线性），说明每次布尔都在对整个实体做重剖分/重聚类。
**工业后果**：一个普通支架 20–40 个孔，NX 里秒级完成；这里 40 孔 39 s，且参数一改（C8 显示缓存命中 0）
就全量重算。这直接摧毁交互式设计体验。

### P1-5 "型腔切进孔壁"的 STEP 不是往返稳定的

**证据**：E3/F2/G1。进程内体积精确（369511.506），但导出→重解析后 375478.089（+1.6147%），
且**重解析后的三角网格体积也变**（370354 → 375478），说明文件描述的实体真的不同（不是仅体积公式错）。
G1 显示：进程内圆柱面 1 个 loop / 8 条 coedge，重解析后也是 1 loop / 8 coedge，拓扑计数一致，
但几何量不同 → 导出/解析在**被平面裁剪的圆柱面**上有几何不一致。
**工业后果**：孔 + 型腔/沉台/凸台是极常见的组合（轴承座、螺栓沉孔旁的避让）。文件能打开、类型标 `MANIFOLD`，
但第三方系统看到的形状可能与设计不符。**本审计没有第三方 STEP 校验器，无法判定是 writer 还是 parser 的问题**
（见 §8），但"自己的 writer + 自己的 parser 往返差 1.6%"本身就是不可接受的。

### P1-6 没有曲面建模（这是能力边界，不是 bug）

* `GeometryKernelTrait` 14 个方法里没有 sphere/cone/torus 构造（C10）；
* 放样输入是折线截面，没有控制网（C10）；
* `exact_boolean` 没有 NURBS-NURBS、球-圆柱、环面、非共轴圆柱-圆柱的解析路径；
* `healing.rs` 无 rolling-ball G2 UV 裁剪（项目自己也在 README "Known boundaries" 里承认）；
* `class_a_surf.rs` 的 NURBS 薄板加厚是内部路径，用户不可达。
**工业后果**：消费电子、汽车外覆盖件、叶轮/叶片、注塑件、任何"自由曲面"工作全部不可做。
* 值得注意的是：导出侧其实**能写真正的 B-spline 面**——82 件里 **21 件**带 `B_SPLINE_SURFACE_WITH_KNOTS`
  （车身覆盖件、涡扇转子/叶片、螺旋弹簧）。但这些面是**硬编码生成器**（`mechanical_features` / `class_a_surf`）
  造出来的，用户没有输入控制网、编辑曲面或求 NURBS 交线的路径；`06_Left_Door_Shell` 的 11 个 B-spline 面
  用户连一个控制点都改不了。

### P1-7 没有图纸能力（无尺寸、无标注、无 PMI）

**证据**：B4（96 LINE + 4 CIRCLE，`DIMENSION` 0 个、`TEXT` 0 个）；C6（`DATUM_FEATURE`/`GEOMETRIC_TOLERANCE` 0 个）；
`hlr_drafting.rs` 无任何 dimension 函数；`StepPmiAnnotation` 无生产者。
**工业后果**：机加工/检验靠 2D 图纸或 MBD（AP242 PMI）。本系统两者都没有：
DXF 只是线框三视图，STEP 里没有任何公差语义。**它无法交付一张可下厂的图。**

### P2-8 镜像/折面回退：自家 82 件里 7 件是折面，另有 5 件是全平面多面体

**证据**：`audit_harness/analyze_step.py` 对 82 件统计；A19 显示 `mirror_solid` 丢 `exact_brep`。
**后果**：折面件（转向机壳体、制动卡钳、风扇轮盘、燃烧室衬套、两根螺栓、后视镜）在下游只能当网格用，
不能做等距/偏置/再布尔。诚实标注（`FACETED_BREP`）是加分项，但能力缺失是硬缺口。
齿轮件（268/424 面全 PLANE）是"用 14 段平面逼近渐开线"，虽然合法，但严格说不是渐开线曲面。

### P2-9 非法几何被静默接受并可导出

**证据**：A16（领结轮廓 → `Ok`、体积 0、非水密）、C9（该实体导出 `MANIFOLD_SOLID_BREP`）。
**后果**：工业内核必须在布尔/拉伸失败时返回诊断，而不是返回一个零体积实体。这里只在 stderr 打一行警告，
API 调用方（MCP/HTTP/DSL）看不到。

### P2-10 DSL 的"工业参数化"名不副实

**证据**：B6/B7/C7/C8/D6。
* 无 `if`/`for`/`fn`/比较运算（B6）——不能写"孔数由参数决定"的零件（只能靠 `pattern_circular(count=...)` 这种内置）；
* 不能从具名实体继续串接（B6/D6：`let part = blank |> drill_hole(...)` 报 `Unsupported ... operation 'blank'`）；
* `export_stp`/`unfold_dxf` 是**静默 no-op**（B7）；
* 参数改动后缓存命中 0（C8），全量重算 —— 配合 P1-4 的性能，参数化编辑在大模型上不可用。
**后果**：DSL 能表达"一层平铺的特征列表"，不能表达真实的参数化设计意图（构型选择、阵列数量依赖、
可复用的子特征）。

### P2-11 装配求解器规模与语义

**证据**：H3（3 件收敛）、H4（矛盾配合只报"未收敛"）、H5（200 件不收敛）。
DOF 账本把 `dof_remaining=-8`、`over_constrained=true` 如实报出（chassis），这是诚实的；
但求解器是 Gauss–Seidel 顺序投影 + 50/50 分摊，不是真正的约束最小二乘/牛顿，**没有**：
过约束冲突定位、装配体级质量属性、配合优先级、运动副自由度验证。
**后果**：能演示，不能作为装配设计工具。

### P2-12 文档与代码脱节（影响可审计性本身）

本审计直接核对出的不一致：
* README/CHANGELOG/`AETHER_CAD_REMEDIATION_REPORT.md` 称 **"57 MANIFOLD + 25 FACETED"**；当前 HEAD 实测 **75 + 7**。
* 整改报告称新增 `src/providers/backendClient.ts`；实际文件在 **`src/api/backendClient.ts`**。
* 整改报告称前端 `45/45`；当前实测 **58/58**。
* `CHANGELOG.md` 称 `aether_get_spatial_anchors` 是 `supported:false`；实测空参调用返回 `supported:true, status:ok`。
这些都不影响功能，但意味着**项目自述不能作为验收依据**——而它把大量验收都建立在自述 + 自写测试上。

---

### P2-13 倒角超限是"静默夹紧"（代码级观察，未能复现触发条件）

`healing.rs:70-72`：`apply_chamfer_geometry` 里 `let safe_d = distance_mm.min(max_safe * 0.95);`，
**没有 warning、没有返回值标记**；而同文件 `apply_fillet_with_self_healing` 在同样情况下会返回
`SelfHealingWarningContract`（requested/fallback/reason/suggested_code_patch）。
即同一类"几何放不下"的降级，圆角会报告，倒角不会。
本审计的盒棱倒角（5 mm、40 mm）都落在安全范围内，**未能触发夹紧**，所以这一条只是代码事实，
不是实测缺陷；但它与 P0-3 的"凹边圆角静默 no-op"是同一个模式：**该报的错不报**。

## 6. 工业场景覆盖

设计办公室的工时大致分布（按常见机械/汽车零部件企业）：概念与曲面 15%、详细零件设计 40%、
装配与运动校核 20%、出图与标注 15%、CAE/CAM/数据交换 10%。对照本系统：

| 场景类别 | 本系统 | 说明 |
|---|---|---|
| 简单棱柱零件（板、支架、法兰、带孔/型腔/倒角） | **可用**（有条件） | 盒/拉伸/旋转/扫掠 + Z/X 通孔 + 锪孔 + 型腔 + 倒角，体积精确；但**不能加圆角**（P0-3），不能抽壳后导出（P0-1） |
| 含圆角/内圆角的零件 | **不可用** | 圆角是折面且凹边静默失效 |
| 抽壳件（壳体、罩盖） | **不可用** | 导出的 STEP 是实心原体 |
| 自由曲面件（外覆盖件、叶片、注塑件） | **不可用** | 无曲面建模能力 |
| 螺纹/齿轮/弹簧等机械特征 | **不可用（用户）** | 只有硬编码生成器；用户无法给自己零件加螺纹 |
| 装配设计 | **不可用** | 无导入/装配树/约束编辑 UI；只能对硬编码装配调参 |
| 干涉/间隙校核 | **不可用** | 平板互穿 1 mm 与 50 mm 都检不出（P0-2） |
| 运动学 | 演示级可用 | 曲柄滑块能扫掠并检出障碍 |
| 出图 / 标注 / GD&T | **不可用** | 无线框以外的任何东西 |
| STEP 交付（简单件） | **可用**（有条件） | 75/82 精确 `MANIFOLD`，有 PCURVE/解析面；但涉及抽壳/型腔穿孔时不可信 |
| IGES 交付 | **不可用** | 实体无法导 IGES |
| CAE 前处理 | **不可用** | 体素 FEA 玩具级，无求解器接口 |
| CAM | **不可用** | 无 |
| PDM/PLM/版本 | **不可用** | 无 |
| 多人协同/权限/审计 | **不可用** | 无 |

**折算**：真正"能用"的只有"简单到中等复杂度的棱柱零件实体建模 + STEP 导出"这一块，且排除了抽壳与圆角。
按工时占比，这大约是设计办公室工作量的 **5%–10%**；而"可交付/可检验"的图纸链条（出图、公差、PMI）
覆盖 **0%**。

---

## 7. 到工业成熟的距离

### 7.1 差距清单（严重度 / 工作量估计）

| # | 差距 | 严重度 | 估计工作量（有经验内核团队） |
|---|---|---|---|
| G1 | **导出完整性类别**：shell/类型腔穿孔/镜像等"导出 ≠ 内存模型"的静默不一致。需要"导出前用独立路径重算并比对体积/面积/拓扑"的强制门，并修 shell 的 exact_brep 继承 | 致命 | 2–4 人月（修 + 为每个特征组合建往返门） |
| G2 | **干涉窄相**：实现任意三角网格-网格相交（BVH + 三角形对求交 + 深度估计），而非"严格穿刺/整件包含" | 致命 | 1–2 人月 |
| G3 | **真实圆角**：滚球/等半径 & 变半径圆角，含凹边、曲面边、圆角止裂 | 致命 | 6–12 人月（或集成 OCCT） |
| G4 | **曲面内核**：NURBS-NURBS SSI、裁剪、偏置、加厚、混合（Class-A） | 致命 | **多年**（自研不可行，建议集成 OCCT/Parasolid） |
| G5 | **布尔性能与鲁棒性**：需要 100× 提速 + 稳健的容差模型（面上 BVH、增量重剖分、缓存） | 高 | 6–12 人月，且依赖 G4 的底座 |
| G6 | **全局容差体系**：每实体/每边容差、容差传播、缝合/修复（healing 完整化） | 高 | 6–12 人月 |
| G7 | **出图子系统**：视图、剖视/局部放大、尺寸、公差、符号、图框/标题栏、PDF 出图 | 高 | 12–24 人月（或集成） |
| G8 | **PMI/GD&T 的 AP242 语义**：从"能写 `DATUM_FEATURE` 字符串"到"语义正确且被下游识别"，先要有 PMI 数据模型 + 标注 UI | 高 | 3–6 人月（仅数据链路，不含 UI） |
| G9 | **装配子系统**：装配树、约束编辑、DOF/冲突诊断、大装配 LOD、配合语义 | 高 | 12–24 人月 |
| G10 | **导入**：第三方 STEP AP242/AP214 读入（当前只读自己写的子集）、DXF/IGES 读入 | 高 | 6–12 人月 |
| G11 | **测试与验证体系**：现在是 175 个自写用例、无第三方基准（无 NIST/ABC 数据集、无 CATIA/NX 交叉校验的自动化门） | 中高 | 3–6 人月建体系 |
| G12 | **DSL/参数化**：控制流/函数/命名实体串接、增量缓存、约束驱动 | 中 | 3–6 人月 |
| G13 | **文档可信度**：所有自述数字必须由 CI 自动生成并与代码同版本 | 中 | 1 人月（但文化成本更高） |
| G14 | **工程化周边**：多用户、许可、支持、插件/API 生态、认证（ISO 9001/IEC 62304 类不适用；几何验证需独立认证） | 中 | 无限期，取决于商业模式 |

### 7.2 最短可信路径

**结论：自研内核这条路走不通，最短路径是"保留上层、换掉内核"。**

理由（全部有实测支撑）：

1. 5.86 万行内核里，能精确处理的只有 **4 类解析求交 + 少数专用裁剪例程**（§2.3）；离开这些，误差就是千分之几
   且无提示（A6：−0.369%）。
2. 圆角的真滚球实现被**回退**了（`9524aff`）——说明团队已经评估过"自研滚球圆角"的成本并放弃。
3. 抽壳、镜像、型腔穿孔三类导出缺陷都是"没有统一拓扑/容差模型"的症状；补丁可以修单点，无法修类别。
4. 工业内核的门槛是**鲁棒性的长尾**：相邻面近似共面、退化边、极小面、自交、非流形……这些需要百万行级代码
   和几十年缺陷库。5.86 万行 + 175 个测试无法覆盖。

具体建议（按阶段）：

* **阶段 0（0–3 人月，止血）**：修 P0-1（shell 导出）、P0-2（干涉窄相）、P2-9（非法几何拒绝）；
  加"导出往返一致性"强制门（每个特征组合导出→重解析→体积/面积/拓扑比对，容差 1e-6 相对）；
  对所有自述数字加自动生成门。**这一步做完，它就是一个诚实、可复现、可用于"简单棱柱件建模 + STEP 交付"的工具。**
* **阶段 1（6–12 人月，可用性）**：接入 OCCT（或 Parasolid）作为几何后端，保留现有
  `GeometryKernelTrait` / DSL / MCP / HTTP / UI；把 STEP/DXF/IGES/出图交给成熟实现。
  `aether-kernel` 退化为"快速解析特例 + 高质量网格"的加速层（它的解析特例确实比 OCCT 快且精确，可作为 fast path）。
* **阶段 2（12–24 人月，工业级）**：出图 + PMI + 装配 + 导入 + 容差体系 + 验证基准（NIST/ABC + 第三方 CAD 交叉校验）。
* **阶段 3**：才谈"AI 原生"的差异化（MCP 工具、DSL、语义锚点）——这部分目前是全项目最有特色、
  也最接近可用的部分，但它建立在几何内核之上，内核不可靠时上层价值无法兑现。

**如果只做小众定位**（不追求替代 NX）：把范围收缩为"**参数化棱柱零件的自动生成 + 可验证 STEP 导出**"，
用在"标准件库生成、简单支架批量出图前建模、AI 生成零件的初筛"这类场景；
则 P0-1/P0-2/P1-5 修完即可上线，工作量约 3–6 人月。这条路的代价是永远进不了"设计办公室主力工具"的类别。

---

## 8. 本审计无法确定的项（及原因）

1. **第三方 CAD 对导出 STEP 的真实接受度**（最关键的一项未能确定）。
   本机虽有 CATIA V5 进程，但本审计没有驱动项目的 COM 脚本（`scripts/catia_import_*.py`）重跑；
   且 CATIA 会话可能被其他任务占用。因此 P1-5 的"型腔穿孔 STEP 往返 +1.6%"只能证明**本系统 writer+parser 自洽性失败**，
   不能证明 CATIA/NX 读出来也错。**建议**：用项目自己的 `catia_import_*.py` 对
   `audit_harness` 里 E3 的模型跑一次体积门（当前脚本门限 0.5% 会把这个 1.61% 卡住）。
2. **ISO 10303 合规性**：没有中性校验器（如 NIST STEP File Analyzer、OpenCascade 的读取器）可用，
   只能看实体名和自身往返。`GEOMETRIC_TOLERANCE('...','...',#,#)` 的写法是否合法存疑（AP242 里
   `GEOMETRIC_TOLERANCE` 是抽象超类），但既然没有代码产生 PMI，这条不影响现有输出。
3. **渲染质量**：`aether-render` 的 CPU 光栅与 `gpu_offscreen.rs`(wgpu) 本审计都未做视觉/性能评估。
4. **FEA 正确性**：`fea_lite.rs` 的体素六面体 PCG 未做收敛性/与解析梁对比验证。
5. **CI 在 Linux 上的可复现性**：本机只跑了 Windows；`.github/workflows/ci.yml` 配置本身看起来合理
   （fmt/clippy/test + 前端 frozen lockfile + mock 泄漏检查 + 脚本 py_compile），但未实跑。
6. **200 件配合链不收敛的归因**：H5 的残差 8.0 mm 与本审计给出的约束符号约定可能有关，
   不能断言是求解器缺陷。需要按 `aether-assembly` 的 `PlaneMateDistance` 语义重写用例再测。
7. **三大总装的真实干涉状态**：由于 P0-2（检测器对平板互穿沉默），项目自报的 `clashes=0`
   既不能证伪也不能证实。若要做，需要把 73 个零件的网格两两喂给一个独立的三角-三角相交实现。
8. **8 个未跑通/未测的探针维度**：`aether-decompiler` 的 AAG 特征识别、`aether-math` 草图求解器在欠约束/过约束
   下的行为、`sdf.rs` 的 lattice infill、sheet metal 3D 与管路、`standard parts` 目录的正确性、LLM/VLM 渲染回路
   （`render_multiview_vlm_sheet`）——都不在本审计的时间预算内。
9. **环境导致的 profile 偏差**：本审计在关闭 debug info 的 dev profile 下构建，未跑 `--release`。
   项目自己报告 release 下 `chassis_boundary_eval` 从 184 s 降到 15 s；若采用 release，性能数字会好 3–10 倍，
   但**不改变 §4.3 的超线性结论**（那是算法复杂度，不是编译优化问题）。
10. **历史基线**：本审计只审当前 HEAD。项目声称此前有一次独立审计（`AETHER_CAD_DEEP_ANALYSIS.md`）
    和整改（`AETHER_CAD_REMEDIATION_REPORT.md`）；本审计核对了其中若干数字，发现已与代码脱节（§5.12），
    因此没有把这些历史结论当作证据。

---

## 附录 A：本审计亲自生成的证据文件（均在 worktree 内）

| 路径 | 内容 |
|---|---|
| `audit_harness/audit_probe.rs` … `audit_probe10.rs` | 10 个探针（A1–J1，62 个用例），源码 |
| `audit_harness/analyze_step.py` | 82 件 STEP 实体类型统计 |
| `audit_harness/README.md` | 探针复现命令 |
| `tmp/test_all.log` | 全工作区测试原始输出（175 passed） |
| `tmp/clippy.log` / `tmp/fmt.log` | 门禁原始输出 |
| `tmp/probe_out.log` … `tmp/probe9_out.log` | 9 组探针的 `AUDIT_PROBE` JSON 原始输出（第 10 组 J1 的原始输出见正文引用，未单独落盘） |
| `tmp/exports/{chassis,turbofan,porsche911}` | 本审计重建的 82 件 STEP + 3 个统一装配 |
| `tmp/exports2/chassis` | 确定性对比用的第二次重建 |
| `tmp/step_inventory.json` | 逐件 STEP 统计（面类型/PCURVE/字节数） |
| `tmp/pnpm_install.log` | 前端安装日志 |

## 附录 B：审计自纠记录（保留，便于复核）

本审计的探针里有 2 处**审计员自己算错**的解析值，已在正文更正，并在此记录以免误导：

1. **抽壳体积**：初版把"底板 + 四壁"算成 35,200 mm³，得出"内核体积错 41%"的错误结论。
   正确解析值 = 100·80·2（底）+ 2·(100·2·48) + 2·(76·2·48) = 49,792 mm³，与内核一致 → 抽壳体积**正确**，
   错的是导出（P0-1）。
2. **锪孔体积**：初版把"通孔 + 锪孔"两个圆柱体积直接相加，重复计算了重叠段，得出"0.387% 误差"的错误结论。
   正确解析值 = 240,000 − π·6²·30 − π·11²·8 + π·6²·8 = 234,470.797 mm³，与内核一致 →
   **锪孔几何精确**；这 0.387% 是审计员错误，不是内核缺陷。
3. **位姿导出**：初版用字符串包含 "2500" 判定平移丢失，误报 D2 为 BROKEN；
   改用解析 STEP 的 `CARTESIAN_POINT` 坐标后确认 `max_x = 2510`，**位姿保留正确**（E1）。

保留这三条是因为它们说明：**在这个项目里，"看起来错了"和"真的错了"很容易混淆**——
也正是项目自己的验收体系（全部基于自写断言与自述数字）最脆弱的地方。
