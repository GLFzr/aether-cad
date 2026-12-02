# AETHER-CAD 深度分析报告

> 分析对象：`G:\newcad`（AETHER-CAD，纯 Rust 自研混合几何内核 + 参数化 CAD + AI 原生工作台）
> 分析日期：2026-12-01
> 分析方式：全量代码静态审计（4 条并行深读线）+ **实际编译运行验证** + 对 `exports/` 全部交付物做独立数值复核
> 与项目自带 `AETHER_CAD_HANDOVER_REPORT.md` 的关系：本报告不引用其结论，所有数字均从磁盘产物或我实际运行的命令重新取得

> **后续状态（2026-12-02）**：本报告 §8 的 P0/P1/P2 整改已由后续 Agent 团队执行，进度见 [AETHER_CAD_WORK_PLAN.md](./AETHER_CAD_WORK_PLAN.md)，最终验证见 [AETHER_CAD_REMEDIATION_REPORT.md](./AETHER_CAD_REMEDIATION_REPORT.md)。**本报告正文保持 2026-12-01 审计当时的原始结论，未按整改结果改写**（保留证据可追溯性）。

---

## 0. 结论摘要

**AETHER-CAD 是一个"内核是真的、应用层是演示、验收体系不可证伪"的项目。**

它确实从零写了 34,870 行代码、9 个 crate，不依赖 OCCT/Parasolid，产出了 **82 个能被 CATIA V5 真实打开的 AP242 STEP 零件**、3 套 CATProduct 装配、17 张真实 CATIA 界面截图。这部分是硬的。

但它的三大"工业级总装"本质是**硬编码坐标脚本**；它的验收指标——`17/17 PASS`、`all_watertight=true`、`converged=true`、`clashes=0`、`体积误差 0.000%–2.828%`——**在实现层面全部无法证伪**。我在分析过程中找到了一个被全部校验放过的真实几何错误（零件丢了 6 个减重孔、并且在 Z 方向翻转了 118 mm，而 CATIA 体积误差显示 `0.000%`），它精确说明了这套验收体系的结构性缺陷。

### 评分卡（10 分制，按"是否达到可交付工程要求"打分）

| 维度 | 得分 | 一句话判据 |
|---|---|---|
| 代码与架构组织 | **7.5** | 9 crate 分层干净、契约先行、无 `todo!`/`panic!`、内核核心文件 `unwrap` 极少 |
| 几何内核数学基础 | **6.0** | NURBS 求值/导矢/曲率是教科书级正确实现；解析回转/平面-圆柱求交真实可用 |
| 几何内核工业完备度 | **3.0** | 布尔实际走多面体 BSP；圆角是 2 段折线棱柱；约 87% 的 coedge 无 PCurve |
| CAD 交换格式 | **3.5** | STEP 写得能打开但无 PCURVE/SEAM_CURVE；读回只认自己写的子集 |
| 参数化设计能力 | **1.5** | 三大总装 0 个参数结构体、1546/1279/716 个尺寸字面量、改轴距需改 30+ 处 |
| 装配与运动 | **1.5** | 37/37 件全部 grounded，只有 1 件活动、2 条约束 → 伪收敛 |
| 干涉/质量验证 | **2.0** | 三角窄相只判"严格穿透"；两处"0 干涉"是结构性恒为 0 |
| CAE / DFM | **1.5** | FEA 只能解一根硬编码悬臂梁；DFM 4 条硬编码规则 |
| 上层栈（DSL/MCP/渲染） | **3.0** | DSL 不能引用已定义实体；24 个 MCP 工具 6 真/11 部分/7 桩；渲染是 CPU 光栅 |
| 前端工作台 | **2.0** | 无 node_modules/lockfile、无 postcss、测试文件 0 个用例、默认全 mock |
| 工程卫生（版本/文档/CI） | **1.0** | **0 次 git 提交**；无 .gitignore/README/LICENSE/CI；2.3 GB `target/` 未跟踪 |
| **交付物真实性** | **8.0** | CATProduct/截图/STEP 都是真的，不是伪造 |
| **对外表述可信度** | **3.0** | 数据表诚实，但摘要系统性挑选口径、隐藏不利数字 |
| **综合（作为可交付工程）** | **2.8 / 10** | TRL 3–4：技术演示原型 |

---

## 1. 项目全貌（实测数据）

### 1.1 规模与技术栈

| 项 | 实测值 |
|---|---|
| 总代码量（crates + apps + scripts） | **34,870 行** |
| Rust 源码 | 69 个 `.rs`，约 32.3k 行 |
| 前端 TS/TSX | 8 + 5 个文件，约 1.6k 行 |
| Python（CATIA COM） | 3 个脚本，803 行 |
| Crate | 9 个（contracts / math / kernel / decompiler / assembly / lang / render / mcp / app） |
| 外部依赖 | 76 个 crate（`nalgebra`、`serde`、`bytemuck`、`rayon`、`png`、`naga`、`base64`、`crc32fast`） |
| 工具链实测 | rustc 1.99.0 / cargo 1.99.0 |
| 产物 | `exports/` 475 MB（82 STEP + 3 unified + 3 CATProduct + 82 CATPart + 17 截图） |
| 构建产物 | `target/` 2.3 GB |

### 1.2 我实际运行的验证（不是引用项目自述）

```bash
# 1) 全工作区测试：52 个测试，全部通过，总耗时约 169 s
cargo test --workspace -j 4
#  -> 52 passed; 0 failed; 0 ignored；doc-test 0
#  -> 项目声称的 "52 passed" 属实

# 2) 能力探针的实际输出（必须 --nocapture 才能看到，CI 中不可见）
cargo test -p aether-app --test capability_boundary_eval -- --nocapture
#  -> 17 条 PROBE_JSON，17 条全部 "status":"PASS"  ← 但见 §4.1 的证明力分析

# 3) Lint
cargo clippy --workspace --all-targets
#  -> 93 个 warning（29× needless_range_loop、11× type_complexity、9× 同类…）
```

### 1.3 仓库状态（最刺眼的一条）

| 项 | 状态 |
|---|---|
| `git log` | `fatal: your current branch 'master' does not have any commits yet` |
| `.git` 体积 | 61 KB（0 object、0 ref） |
| `git status` | 34,870 行代码 + 2.8 GB 产物全部 `??` 未跟踪 |
| `.gitignore` | **不存在** |
| `README.md` / `LICENSE` / `CHANGELOG` | **均不存在**（尽管 `Cargo.toml` 声明 `license = "MIT"`） |
| CI / rustfmt.toml / clippy.toml / rust-toolchain.toml | **均不存在** |
| crate 元数据 | 9/9 个 crate 的 `license/description/repository/authors` 全为空（`[workspace.package]` 未被子 crate 继承） |
| 硬编码绝对路径 | 5 处（2 个测试写死 `g:/newcad/...`，3 个 COM 脚本写死 `g:\newcad\exports\...`） |

> 一个 3.5 万行的项目零提交，意味着任何一次误改都不可回滚、无法 code review、无法 bisect。这一条本身就否定了"可交接工程"的定位。

---

## 2. 架构：这部分做得不错

需要先给足信用——架构分层是正经的：

```
aether-contracts  (0 依赖，纯契约：Zero-TNP 选择器、快照结构、GeometryKernelTrait)
      ↑
aether-math  ←  aether-kernel  ←  aether-assembly
      ↑              ↑                  ↑
aether-lang ────────┘                  │
      ↑                                │
aether-mcp ←───────────────────────────┘   (聚合层)
      ↑
aether-app  (CLI / HTTP / 三大总装生成器 / MCP stdio)
      ↑
aether-render  (CPU 光栅 + PNG)
```

**优点（真实存在）**：

1. **依赖图是干净的有向无环图**，没有循环依赖，`aether-contracts` 位于最底层且零依赖——这是正确的"契约先行"设计。
2. **`ExactManifoldSolidBRep` 的数据结构是工业级的**：Solid/Face/Loop/CoEdge/Edge/Vertex 六层齐全，曲面有 6 类解析类型（Plane/Cylinder/Cone/Sphere/Torus/BSpline），曲线 4 类，`transformed_isometry` 对全部类型做刚体变换且**保持解析类型不变**——这一点比很多自研内核做得好。
3. **零 `todo!()` / `unimplemented!()` / `panic!()`** 于非测试代码；内核核心文件 `unwrap` 密度极低（`exact_brep.rs` 0 处、`brep.rs` 1 处、`mechanical_features.rs` 3 处 / 2715 行）。
4. **64 字节二进制网格包协议**设计合理：`#[repr(C)]` + 编译期 `size_of == 64` 断言 + `bytemuck` 零拷贝。
5. **没有把"能跑"当"正确"**：内核里确实存在真正的验证函数（`validate_closed_manifold` 做半边配对、`validate_euler_poincare` 做欧拉示性数）——问题在于**它们没有被系统性地调用**（见 §4.4）。

---

## 3. 真实能力矩阵（逐层，附证据）

### 3.1 内核：数学底子扎实，工业能力约等于 OCCT 的 5–10%

| 能力 | 真实状态 | 证据 |
|---|---|---|
| NURBS 求值 / 导矢 / 高斯曲率 | **真实现且正确** | `nurbs_math.rs:31-279` 是 Piegl & Tiller《The NURBS Book》A2.3/A4.2/A3.2 的逐行实现，我按球面片手算校验 `K=1/r²` 成立 |
| 二次 sketch 求解器 | **真实现且正确** | LM + SVD 阻尼投影；实测 `Converged(dof=0, res=1.4e-14)`、`OverConstrained(conflicts=[4,6])`、`UnderConstrained(dof=1)` 分类正确；切线约束解出 `y=30.000`（解析解正是 30） |
| 解析回转体 B-Rep | **真实现** | 圆柱/圆锥/球/环，`exact_features.rs` 中 489-692 行 |
| 平面-圆柱解析求交 | **真实现** | 垂直→圆、斜切→椭圆（major = r/cos θ），数学正确 |
| **布尔运算** | **实际 всегда 走多面体 BSP** | `tessellator.rs:244-249`：先无条件跑 BSP 得到返回实体，再尝试 exact 并只把结果"挂"成 `exact_brep` 徽章；返回的顶点/面/体积/网格全部来自 40 段多面体 |
| **圆角/倒角** | **不是滚球，是 2 段折线棱柱切割** | `healing.rs:176-183` 把 `RollingBallFilletSolver` 的真实结果 `let _ = ...` **直接丢弃**，随后用 `build_edge_bevel_cutter` + 布尔减；`arc_steps=2`，且把这段直面谎标为 `AnalyticalSurface::Cylinder` |
| **抽壳** | **只覆盖盒形 + Z 向孔** | 含内腔实体退化为"轴对齐包围盒内缩 + 每个圆柱孔加 sleeve"；开面偏移硬编码 `+1.0mm` 与壁厚无关（`healing.rs:376`） |
| **双域一致性（PCurve）** | **87% 缺失** | 全仓 `pcurve_uv: None` **131 处** vs `Some` **19 处**；`validate_three_curve_consistency` 对 `None` 直接跳过 → 空转通过 |
| 自由曲面 SSI | **近似** | 通用分支用 degree-1 折线 B 样条，单条相贯线上限约 48 mm（`max_steps=96 × 0.5mm`），超出静默截断 |
| HLR / 截面 | **很弱** | 只算圆柱轮廓线；"截面图"画的是包围盒矩形 + 圆（`hlr_drafting.rs:344-373`），不是真切片 |
| SDF 点阵 | **近似** | 输出的是体素块外表面（方块面），不是 surface nets；包络用 AABB 而非 B-Rep |

### 3.2 CAD 交换格式

我对 **全部 82 个 STEP 文件做了完整（非截断）实体统计**：

| 指标 | 实测值 |
|---|---|
| 合法 ISO-10303-21 + AP242 FILE_SCHEMA | **82 / 82** |
| `MANIFOLD_SOLID_BREP` | 82 |
| `FACETED_BREP` | **0** ← 与交接报告 §1.1 声称的"非精确件输出 FACETED_BREP"直接矛盾 |
| `PCURVE` | **0（全部 82 个文件）** |
| `SURFACE_CURVE` | **0** |
| `SEAM_CURVE` | **0** |
| 统一装配 STEP | chassis 139,919,990 B（=133.44 MiB）；porsche 27.3 MB；turbofan 26.4 MB |

**关键发现：31 / 82 个零件是"100% 平面面"的多面体，却写成 `MANIFOLD_SOLID_BREP`。**

| 装配 | 纯平面零件数 | 案例 |
|---|---|---|
| porsche911 | 7 / 23 | `18_Front_Alloy_Rim`：8,675 个 PLANE 面、10.0 MB、**0 个圆柱面** |
| turbofan | 6 / 26 | `13_Combustor_Liner`：9,346 面 / 11.0 MB；`26_M16_Hex_Bolt`：8,940 面 / 9.7 MB |
| chassis | 18 / 33 | `08_Front_Knuckle_LH`：**12,719 面 / 13.6 MB**；`33_M12_Bolt`：16,516 面 / 17.6 MB |

这 31 个零件合计 **182.1 MB，占全部 185.1 MB STEP 载荷的 98.4%**。也就是说：**交付物的绝大部分体积，是三角网格披着 B-Rep 的外衣**——没有解析圆柱、没有解析孔，CAM/测量/公差/PMI 全部不可用。

读回方向更窄：`step_parser.rs` 只认自己写出的子集，遇到真实 CAD 极常见的 `AXIS2_PLACEMENT_3D('',#p,$,$)` 就直接报错。"lossless roundtrip" 测试本质是**字符串自双射**。

### 3.3 三大总装：不是参数化设计，是"几何即代码"

| 证据 | 数值 |
|---|---|
| 三个生成器入口参数 | 只有一个输出目录，无任何 spec/config |
| 尺寸字面量数量 | chassis **1,546** / porsche911 **1,279** / turbofan **716** |
| `const` 数量 | 三文件合计 **0** |
| 同一坐标硬编码次数 | 前轮心 `1020.0` 出现 **32 次**；后轮心 `3470.0` 出现 **33 次** |
| 轴距 2450 是否驱动几何 | **否**——只出现在报告字符串与数字字段（`chassis.rs:1722`、`porsche911.rs:1104`），无任何代码用它推导零件位置 |
| 改后轴 +10 mm 需改动 | **≥30 处**（跨 chassis.rs 与 porsche911.rs，含 15+ 个悬架端点字面量、20 行实例放置、后翼子板/轮拱截面、以及硬编码的规格字符串） |
| `aether-lang`（自家参数化 DSL）是否参与 | **完全没有**——三个生成器从未 `use aether_lang` |

工程特征普查（这是"工业零件"与"几何块"的分界线）：

| 特征 | chassis.rs | turbofan_engine.rs | porsche911.rs |
|---|---|---|---|
| fillet | **0** | **0** | 2 |
| chamfer | **0** | **0** | 0 |
| draft（拔模） | **0**（恒传 0.0） | **0** | **0** |
| 壁厚建模 | 无（实心 CSG 块） | 部分（燃烧室壁厚 16 mm） | 有（等厚加厚壳） |

加厚壳的厚度：机盖 8 mm、翼子板/车门 10 mm、保险杠/后翼子板 12 mm、座舱顶 14 mm、尾翼 18 mm、座椅 28 mm——真实汽车覆盖件是 **0.9–1.5 mm**，即**放大了 7–15 倍**。

质量失真的量化（用 manifest 体积 × 常规密度，仅作量级判断）：

| 零件 | 体积 | 折算质量 | 真实参考 |
|---|---|---|---|
| 底盘地板 `CHS-FLR-01` | 126.3 L | 铝 → **341 kg** | 50–80 kg |
| 后副车架 `CHS-RSB-06` | 52.8 L | 铝 → **143 kg** | 20–30 kg |
| 座舱顶 `992-CAB-008` | 49.3 L | 铝 → **133 kg** | ~10 kg |
| 后轮胎 `992-TIR-R21` | 49.0 L | 橡胶 → **59 kg** | ~15 kg |
| 后轮辋 `992-RIM-R21` | 11.8 L | 铝 → **32 kg** | 11–12 kg |
| 燃烧室 `CFM-CMB-13` | 9.0 L（16 mm 壁厚） | Inconel → **74 kg** | 十几 kg |

### 3.4 上层栈：链路"看起来全都有"

```
LLM/Agent ──(外部驱动，仓库内零 LLM 客户端)──> MCP stdio (24 工具)
   └─ 断点：7/24 工具是桩，且缺状态时静默返回 Mock 假几何
        └─> aether DSL：21 个 op 真打内核
             └─ 断点：Expr::Ident 只查参数字典，不能引用已定义实体 → 无特征树、无装配布尔
                  └─> HybridGeometryKernel（真几何）
                       ├─> CPU 光栅 + PNG（真，但零 GPU；3 个 WGSL 只被 naga 静态校验）
                       └─> STEP/STL/3MF（真）；IGES/钣金 DXF（硬编码假数据）
Workbench UI：默认 mock 状态，无 node_modules/lockfile/dist，AI 面板无提交路径
```

**MCP 工具实测分类（24 个）**：真实现 **6** / 部分实现 **11** / 桩 **7**。

我逐条亲自复核过的桩：

| 工具 | 实际行为 | 行号 |
|---|---|---|
| `aether_render_section_cut` | 只返回字符串 `"Section cut at Z = ... generated."`，零计算 | `tools.rs:380-383` |
| `aether_fit_nurbs_from_point_cloud` | 只数一下输入点数，回一个 `loft_g3(...)` 文本，不拟合 | `tools.rs:464-469` |
| `aether_evaluate_surface_continuity` | 用**硬编码的 4×4 控制网**，与当前模型无关 | `tools.rs:391-427` |
| `aether_run_fast_fea_static` | FEA 真实，但几何**硬编码 100×20×10 悬臂梁**，与用户零件无关 | `tools.rs:489-502` |
| `aether_assemble_kinematic_joint` | 硬编码 20×10×10 刚体，忽略 `joint_kind` 入参 | `tools.rs:517-536` |
| `aether_search_standard_parts` | 返回硬编码 `"// ISO 4762 ... drill_hole(diameter=6.6mm)"` 字符串，无标准件库 | `tools.rs:555-562` |
| `aether_get_spatial_anchors` | 返回 `state.spatial_anchors`，而该字段**全仓无任何写入点** → 永远 `[]` | `tools.rs:356-361` |

**最危险的一点**：缺状态时 8 个生产调用点都走 `default_fallback_snapshot()`，而它调用的是 `DeterministicMockKernel`（返回固定 120×70×55 长方体、`is_watertight: true`）。返回结果里**没有任何 `source: "mock"` 标记**——LLM 无法区分拿到的是真几何还是假几何。对"AI 原生 CAD"来说，这是最坏的失效模式：模型会基于假数据自信地继续推理。

**另一个实证**：`test_mcp_24_tools_schema_and_dispatch` 对 24 个工具各用空参数 `{}` 调一次，只断言 `result.is_some()`——不校验任何输出。所以 7 个桩全部"测试通过"。

**前端**：`apps/workbench-ui` 没有 `node_modules`、没有 `package-lock.json`、没有 `dist`；`tailwindcss 3.4` 但**没有 `postcss.config.js`**（也没有 postcss/autoprefixer 依赖），而所有样式都靠 Tailwind utility class → 构建产物无样式；`src/workbench.test.ts` 里 `describe/it/test` 计数为 **0**（顶层直接跑断言），`npm test`（`vitest run`）会报 "No test suite found"；默认 `backendStatus: "mock"`，视口里 4 个建模步骤共用同一个长方体网格（参数变化不改变形状）；mock 导出器生成的 STEP/IGES 在结构上是无效的（`CLOSED_SHELL` 直接指向 `CYLINDRICAL_SURFACE`，无 ADVANCED_FACE）；后端已有的 64 字节零拷贝二进制端点，前端**从未调用**。

---

## 4. 七个核心发现（每条附可复现证据）

### 4.1 发现一：「17/17 PASS」不是测试结论，是打印出来的字符串

`capability_boundary_eval.rs` 共 722 行、17 个探针，但**整个文件只有 7 个 `assert!`**。拆解如下：

| 类别 | 数量 | 说明 |
|---|---|---|
| 状态**硬编码** `"PASS"` | **7** | T1.3 / T1.4 / T2.3 / T3.2 / T5.1 / T6.1 / T6.2 —— 即使几何条件全假，也打印 PASS |
| 条件判断，但条件为假只输出 `"WARN"`（**不会让测试失败**） | **10** | T1.1 / T1.2 / T1.5×2 / T2.1 / T2.2 / T3.1 / T4.1 / T7.1（+1） |
| 真正的硬断言 | **7** | `:108, 138, 279, 342, 459, 570, 720`，最多给约 6 个探针兜底 |

`emit_probe()` 本身只做 `println!("PROBE_JSON:...")`。**结论：即使 10 个条件探针全部退化，`cargo test` 依然全绿，HTML 报告依然可以写 17/17。** 我实测跑出 17 个 PASS，但这个"17/17"的真实证明力约为 **6/17**。

同类问题：C1-C4 中 C1 的状态也是 `if ... {"PASS"} else {"WARN"}`，且它依赖的 `damp.has_exact_brep` **没有被 assert**。

**并且**：探针的 `boundary_note` 字段承担了大量"能力声明"（例如 "BSP_EPS=1e-4mm 安全解析至 R=0.05mm 微特征"），但这些都是文案，没有任何断言与其绑定。

**探针自己的数据还抽了自己的脸**：

| 探针 | 自己的 metric | boundary_note 的说法 | 判定 |
|---|---|---|---|
| T1.5 | 12 孔 **1284.4 ms** / 24 孔 **6854.9 ms** | "scales **nearly linearly**" | **2 倍孔数 → 5.34 倍耗时**（复杂度 ≈ O(n^2.4)），结论与自己的数据相反 |
| T7.1 | 冷 1167.1 ms → 热 1128.9 ms（命中 2/4） | "Structural DAG cache **skips** unchanged upstream CSG steps" | 命中率 50% 只换来 **3.3%** 加速；且 4 个简单特征要 1.1 s，本身极慢 |

### 4.2 发现二：「精确 B-Rep」的真相：82 件里 31 件是多面体，占交付载荷 98.4%

见 §3.2 的完整统计。要点重述：

- **`FACETED_BREP` 出现次数 = 0**，全部 82 个文件都写成 `MANIFOLD_SOLID_BREP`。这直接否定了交接报告 §1.1/§6.1 关于"BSP 兜底输出 FACETED_BREP"的表述。
- 真正的问题不是格式名，而是**内容**：`08_Front_Knuckle_LH.stp` 有 12,719 个 `ADVANCED_FACE`，全部是 `PLANE`，**零解析圆柱面**。一个"多轴铸锻转向节"里没有任何解析曲面。
- 98.4% 的交付字节是平面三角形。因此 CATIA 打开后是"一个实体"，但 CAM 拿不到可加工的圆柱/球面，测量拿不到尺寸，公差标注无从附着。

### 4.3 发现三：体积一致性真相 —— 82 件逐件复核，19 件偏差 >1%，最大 60.5%

我从 `exports/*/catia_import_report.json` 与 manifest 独立重算了全部 82 件（HTML 报告的数据表也逐行核过，三方一致）：

| 门槛 | 零件数 / 82 | 占比 |
|---|---|---|
| 偏差 > 0.01% | 54 | 66% |
| 偏差 > 1% | **19** | 23% |
| 偏差 > 2.828%（交接报告宣称的上限） | **12** | 15% |
| 偏差 > 5% | 8 | 10% |
| 偏差 > 10% | 5 | 6% |
| 偏差 > 20% | 3 | 4% |

最差 12 件：

| 零件 | 偏差 | 交接报告的说法 |
|---|---|---|
| `11_HPC_Rotor_Disk_Stage` | **60.511%** | 未提及；同段写"解析件精度**高度一致**" |
| `24_Fuel_Manifold_Tube_YBC` | 21.546% | 未提及 |
| `15_HPT_Rotor_Stage_Inconel` | 21.477% | 未提及 |
| `05_Bypass_OGV_Stator_Ring` | 14.037% | 未提及 |
| `09_Rear_Quarter_Body_Shell` | 11.152% | 未提及 |
| `03_Fan_Blade_Twisted_Ti` | 8.662% | 被说成"扭转叶**微差**" |
| `23_Carbon_Bucket_Seat` | 6.522% | 未提及 |
| `08_Cabin_Greenhouse_Roof` | 5.966% | 未提及 |
| `10_Rear_Bumper_Diffuser` | 4.897% | 未提及 |
| `04_LPC_Booster_Rotor_Disk` | 4.457% | 未提及 |
| `25_Helical_Damper_Spring` | 4.222% | 未提及 |
| `02_Front_Bumper_Apron` | 3.570% | 未提及 |

**两个必须区分开的机理（否则会误判）**：

1. **约 0.411% 的恒定偏差是"测量假象"，不是几何错误。** 观察到的规律是：凡由回转/扫掠面构成的零件，偏差都精确落在 **0.411%**（`12_Front_Damper`、`13_TopMount`、`16_Tie_Rod`、`17_Column_Shaft`、`28_DropLink`、`29_Hub`、`32_Half_Shaft` 等一批）；而纯平面解析件（`01_Floorpan` 0.001%、`02_Sill` 0.000%、`03_CrashBox` 0.001%、`31_Caliper` 0.000%）与 16 个 `exact=false` 的 BSP 多面体件（0.000%–0.003%）几乎为零。原因：内核的 `volume_mm3` 是**对三角网格用散度定理算的**（`brep.rs:856-898`），而 40 段离散柱面相对真圆的内接多边形面积比为 `(n/2π)·sin(2π/n)`，n=40 时 = 0.995907，即低估 **0.409%**。CATIA 对解析曲面做精确积分，于是正好差 0.411%。BSP 件之所以是 0.000%，是因为内核与 CATIA 用的是**同一套三角面**。**结论：这是内核"报告的体积"错了（低估约 0.41%），不是导出的几何错了。**
2. **>1% 的偏差是真问题。** 我用解析值独立校验 `11_HPC`：轮盘环带（r 135→190，宽 46）解析体积 = **2,583,175 mm³**；CATIA 得 **2,817,239 mm³**（多了 9%，恰好是 12 边形外接 + 12 片叶片 4–6 mm 厚的合理量级）；而内核自报 **4,521,980 mm³**（比环带多 75%）。**CATIA 是对的，内核的体积是错的。** 这是内核在"精确 B-Rep 的三角化体积"上的真实 bug。

**公平地说**：HTML 报告的数据表是**诚实的**——它把这 60.511%、21.477%、11.152% 都列出来了一行不少。问题出在 **Markdown 交接报告的摘要层**：它把 turbofan 的三列写成"解析件精度高度一致（如 `02` 误差极小，`03` 扭转叶微差）"，把 8.66% 叫"微差"，并对 60.5% 只字不提；chassis 列的"0.000% – 2.828%"恰好是 HTML 表里 chassis 那一段的 min–max（用 `|Δ|/catia` 为分母），但被放在"CATIA 体积误差参考"这一行，读者会误以为这是全局精度指标。

### 4.4 发现四：一个真实几何错误，穿过了所有校验（最重要的一条）

**这是我找到的最有说服力的证据：整套验收体系无法发现"零件错了"。**

对象：`CHS-SIL-02` 门槛梁（`02_Side_Rocker_Sill_Beam.stp`）。源码意图（`chassis.rs:456-474`）写得很清楚：
> "Extruded Aluminum Side Rocker Sill Beam (Exact B-Rep Box + **6 Clean Lightening Bores**)"

实际交付：

| 检查项 | 实际值 | 应该值 |
|---|---|---|
| `face_count` | **6** | 有 6 个孔的话至少几十面 |
| `vertex_count` | **8** | 同上 |
| STEP 里的 `CYLINDRICAL_SURFACE` | **0** | ≥6 |
| `volume_mm3` | **14,950,600.0** | = 1810×70×118 = **未开孔方盒精确体积** |
| bbox Z | **7 .. 125** | 设计意图 Z 125..243（向上生长） |

**根因（我算过，可复现）**：`extrude_polygon_exact` 的局部坐标系是
```
z = plane_normal = (0,1,0)
hint = (1,0,0) → x = (1,0,0)
y = z × x = (0,0,-1)          ← 关键：y 指向 −Z
```
于是轮廓第二坐标 `p[1] ∈ [0,118]` 映射到 `Z = 125 − p[1]`，实体落在 **Z 7..125**；而 6 个孔是按"Z 向上"的假设建在 **Z = 184、半径 24**（即 Z 160..208），**完全在实体之外**（Y 方向 −45 也已在实体外）。布尔减因而是一次**静默空操作**。

**它穿过了全部这些关卡**：

| 关卡 | 结果 |
|---|---|
| `is_watertight` | `true` ✅ |
| `has_exact_brep` | `true` ✅ |
| CATIA 导入 | `status=OK, bodies=1, shapes=1, hybrid_bodies=0` ✅ |
| **CATIA 体积对比** | **误差 0.000%** ✅（因为两边都是同一个错误的方盒！） |
| 集成测试 `chassis_boundary_eval` | 只断言 watertight / converged / 0-clash ✅ |
| 交接报告 | 计入 "33/33 全部闭环通过" ✅ |

**最讽刺的一点**：项目自己写了能抓这个 bug 的检测器——`introspection.rs:20-26` 的 `ERR_NO_OP_BOOLEAN`（体积增量 ΔV=0 时报警），MCP 的单元测试还专门验证了它（`server.rs:205`）。但**三个总装生成器从未调用过这个审计器**（`grep GeometryHealthAuditor crates/aether-app/src/*.rs` → 无结果）。

同类未被发现的坐标/朝向问题还有若干（例如悬架连杆端点与转向节孔心相差 29–51 mm、轮端法兰与轮辋安装面轴向错开 76–121 mm）——这解释了为什么"0 干涉"很容易成立：不少零件本来就没接上。

### 4.5 发现五：装配是"按坐标摆好"，不是约束求解

`mates.rs` 是一个 SE(3) 交替投影（Gauss–Seidel）求解器，只支持 4 类约束，无自由度分析、无冲突诊断、无环路闭合。更关键的是**它在三大总装里根本没被真正使用**：

| 总装 | 零件 grounding | 活动件 | 约束数 | 注入扰动 | 报告 |
|---|---|---|---|---|---|
| Porsche 911 | **37/37 全部 `is_grounded: true`**，随后 `parts[22] = false` | **1**（Rim_FL） | **2**（同轴 + 共点） | (15,−20,10) mm | `converged=true, max_residual=0.0, iters=2` |
| CFM56-7B | 全 grounded → 放开 1 件 | 1（Bearing_Inner_Race_1） | 2 | (8,−12,9) mm | 同上 |
| 992 底盘 | 全 grounded（`is_grounded: true` 出现 2 次、`false` 0 次） | 1（Hub_Bearing_FL） | 2 | (8,−12,6) mm | 同上 |

流程是：**先把那唯一的活动件人为挪开 15–27 mm，再用两条"恰好完全可满足"的约束把它拉回原坐标** → 第一遍投影把残差清零，第二遍检测到 0 即退出 → `iterations=2, max_residual_mm=0.0`。

**而且求解结果不进入交付物**：STEP 导出用的是原始 `placements`，不是求解后的位姿。所以"装配求解"对产物零影响。

另外 `solve_mates` 有一个真实漏洞：`max_iters=0` 时循环不执行、`max_res=0.0` → **返回 `converged=true`**。

### 4.6 发现六：三处"0 干涉"里有两处是结构性恒为 0

| 结论 | 实现 | 可信度 |
|---|---|---|
| 静态装配 `clashes=0` | AABB 粗筛 + 三角形严格穿透（`mates.rs:290-414`） | **C−**：只判"边穿过三角形"，漏共面贴合、漏完全包含、`d<=1e-4` 直接判不重叠；且检测网格 ≠ 导出 B-Rep |
| `steer(±32°)=0` | 绕主销转 5 个角总成 vs 6 个静态件做三角窄相 | **C**：唯一真做的运动检查，但范围小、静态件集合含错项 |
| `jounce(±45mm)=0` | 曲柄滑块解析 + **纯 AABB** | **不成立**：滑块位置计算**忽略 `world_origin`**，且只把 `is_ground` 件当障碍；障碍副车架 AABB x∈830..1210，滑块 x∈105..195 → **永远不可能重叠** |
| `n1_kinematic_sweep_clashes=0` | 绕 X 轴旋转叶尖半径比较 | **恒为 0**：绕 X 轴旋转不改变 yz 半径，72 步结果恒等于 756 mm，与 `cowl_r_in=796` 比较恒为 0 |

**因此"0 干涉"不能作为工程结论**。而且它检验的是内部三角网格，与交付给 CATIA 的 B-Rep 不是同一套几何——§4.3 已证明两者在 19 个零件上差 >1%，最大 60.5%。

### 4.7 发现七：验收链路里缺失的一环是"断言"

把上面串起来，会看到一个清晰的模式——**项目有能力，但没把能力接到验收上**：

| 项目已经具备的能力 | 是否接入验收 |
|---|---|
| `validate_closed_manifold`（真正的半边配对校验） | 全仓仅 **2 处**生产调用（`exact_boolean.rs:1868`、`mechanical_features.rs:1853`）；blisk/revolve/feature 等大量构造路径从不校验 |
| `validate_euler_poincare` | 校验失败时**静默不挂 exact_brep**，返回 `Ok`，无 warning |
| `ERR_NO_OP_BOOLEAN` 空操作检测 | MCP 层有、单元测试有；**三个总装生成器从不调用** |
| 自愈（self-healing fillet） | 真实有效（15 mm → 5.76 mm 回退），但只处理 `radius` 一个字段 |
| 真实的 CATIA COM 校验 | 只数 `bodies/shapes/volume`，不校验特征数量、孔位、壁厚 |
| 17 个能力探针 | 7 个硬编码 PASS、10 个 WARN 不失败 |
| 52 个测试 | 断言以 `is_watertight`/`contains("...")`/`faces.len()==7` 为主，几乎无"几何精度/工程正确性"断言 |

**一句话：这是"充满自证式断言"的测试体系——被验证的对象和被信任的对象是同一个（内核自己说 `is_watertight=true`，测试就信）。**

补充两个安全/健壮性缺陷：

- `server.rs:134` 的 HTTP 只 `read` **一次 64 KB**，不处理 `Content-Length` 分片；body 跨 TCP 段即被截断，随后 JSON 解析失败被 `unwrap_or_else(|_| json!({}))` **静默吞成空参数**（返回 200）。
- `server.rs:163` 设置 `Access-Control-Allow-Origin: *` 且无鉴权 → 任意网页可通过浏览器驱动本地内核（`/api/evaluate` 可跑任意 DSL），虽只绑 127.0.0.1 但不受浏览器来源限制。

---

## 5. 工程卫生（这一项拉低了整体可信度）

| 项 | 状态 | 影响 |
|---|---|---|
| 版本控制 | **0 次提交** | 不可回滚、不可 bisect、无法 code review |
| `.gitignore` | 缺失 | 2.3 GB `target/` 与 475 MB `exports/` 处于未跟踪态 |
| README / LICENSE / CHANGELOG | 全缺 | 与 `license = "MIT"` 声明矛盾；无法合规分发 |
| crate 元数据 | 9/9 缺 license/description/repository | 无法 `cargo publish`，无法做 SBOM |
| CI | 无 | 52 个测试靠人手跑；探针输出必须 `--nocapture` 才可见 |
| 格式化/lint 配置 | 无 `rustfmt.toml`/`clippy.toml` | 93 个 clippy warning 无人守门 |
| 工具链固定 | 无 `rust-toolchain.toml` | 换机器行为可能漂移 |
| 可移植性 | 5 处硬编码 `g:/`、`g:\` | 2 个集成测试 + 3 个交付脚本换盘符即失效；测试还会写进真实交付目录 `exports/ssi_probes` |
| 文档一致性 | 端口 8787（文档） vs 7878（代码）；"117 实例"（注释） vs 104（manifest）；"31 件"（注释） vs 33（manifest）；"FACETED_BREP"（文档） vs 实际 0 次 | 交接文档不适合作为唯一事实来源 |

**这是我最建议优先修的一块**——它成本极低（半天工作量），但对"可交接性"的提升最大。

---

## 6. 值得肯定的部分（不掺水的清单）

为了避免只呈现负面，以下是我实测/复核后确认**确实做到了**的：

1. **从零实现的正确 NURBS 数学**：B 样条基函数各阶导（A2.3）、有理曲线/曲面导矢（A4.2）、第二基本量与主曲率，逐行对齐 Piegl & Tiller；我用球面片独立验算 `K = 1/r²` 通过。这是很多"自研 CAD"根本没有的底子。
2. **正确的 LM + SVD 草图求解器**：`Converged(dof=0, res=1.4e-14)`、过约束识别出 `conflicts=[4,6]`、欠约束 `dof=1`、切线约束解出 `y=30.000`（解析值 30）。分类与数值都正确。
3. **正确的解析几何计算**：`loft_4to4` 体积 `1960.0`（棱台解析值 h/3·(A₁+A₂+√(A₁A₂)) = 1960 精确）；`shell_3mm` 体积 `73,068.0`（100×80×50 挖 94×74×47 精确）；曲柄滑块行程 `80.00 mm`（= 2×曲柄 40）；T1.1 孔体积误差 `0.0246%`；T1.6 微孔 `99.9922 mm³`（=100 − π·0.05²）。
4. **真实可用的 CATIA V5 集成**：3 个 `.CATProduct` 文件头为 `V5_CFV2`（CATIA 二进制格式），82 个 `.CATPart` 同为真二进制，17 张 JPG 抽查确认是真实 CATIA 界面（规范树、NAUO 命名齐全），不是渲染伪造。三个脚本正确地避免了 `app.Quit()`，用 `ActiveDocument` 取文档——这是踩过坑才写得出的代码。
5. **82 个 STEP 全部是合法的 ISO-10303-21/AP242**，实体结构完整，CATIA 全部能打开（82/82 OK）。
6. **真实的 CPU 光栅渲染器**：`headless_vlm.rs` 实现了透视/正交投影、重心坐标插值、NDC 深度缓冲、4 象限并行、PNG 编码、Bresenham 边线——出图是真的（只是零 GPU）。
7. **真实的机械特征数学**：渐开线齿廓公式（`psi_b = π/2Z + inv(α)` 等）正确；螺旋弹簧闭口磨平 + 压并/自交 DFM 拦截有效；YBC 弯管升级为 `CYLINDRICAL + TOROIDAL + PLANE` 解析拓扑并带最小弯径校验（`DFM-TUBE-002`）。
8. **自愈闭环是真闭环**：fillet 半径超限时 12 步二分回退（15 mm → 5.76 mm），并产出 `SelfHealingWarningContract` + 建议补丁，`aether_trigger_self_healing_loop` 能真的改源码并重新求值。
9. **代码风格克制**：无 `todo!`/`unimplemented!`/`panic!`；内核核心路径 `unwrap` 极少；错误信息带上下文。

**这些加起来说明一件事：作者懂几何、懂数值、也真的驱动过 CATIA。** 问题不在"不会做"，而在"把演示当成了验收"。

---

## 7. 差距定位：这个内核离"工业级"有多远

| 维度 | OCCT / Parasolid | AETHER-CAD 现状 | 差距 |
|---|---|---|---|
| 代码规模 | OCCT ≈ 400 万行 / 30 年 | 3.5 万行 | ~1/100 |
| 布尔 | 解析/容差曲面求交 + 鲁棒退化处理 | 多面体 BSP（40 段离散） | 能力层级差 1–2 代 |
| 曲面求交 | 通用 NURBS-NURBS SSI | 平面-圆柱等少数特例 + 折线近似 | 覆盖率 <10% |
| PCurve / 双域一致性 | 强制约束 | 87% coedge 无 PCurve | 未建立 |
| 倒角/圆角 | 变半径滚球 + 顶点 blend | 2 段折线棱柱切割 | 不是同一类算法 |
| 抽壳 | 通用等距 + 自交处理 | 盒形 + Z 向孔 | 覆盖率极低 |
| STEP | 全 AP203/AP214/AP242 双向 | 单向子集，无 PCURVE/SEAM | 编译级差距 |
| IGES | 完整 | Type 128 权重恒 1、无有理表达 | 弱 |
| 装配约束求解 | DOF 分析 + 冲突诊断 | 1 活动件 + 2 约束 | 未建立 |
| 干涉检测 | B-Rep 精度 + 包含判定 | 三角严格穿透 | 中等 |
| 制造特征 | 孔/槽/筋/拔模/螺纹/钣金全套 | 少量特例 | 早期 |

**结论**：几何内核本体大约覆盖商业内核 **5–10% 的功能面**，且在"精确性"这一最核心的承诺上用的是"解析数据结构 + 多面体算法"的混合体。这不是黑点——纯 Rust 从零做 3.5 万行已经很有分量——但对**对外表述**来说，"工业级"这个词目前没有依据。

---

## 8. 改进路线图（按性价比排序）

### P0 — 让"验收"变成真的（成本低、收益最大，建议 1–2 周）

1. **消灭自证式断言**。把 `is_watertight` 改成**计算出来的属性**：
   - exact 路径：不要信 `outer_shell.is_closed` 字面量，改成对拓扑做一次完整校验（半边配对 + 顶点坐标与曲线端点一致 + 无悬空边），失败即 `Err` 而非静默不挂。
   - 网格路径：`volume_mm3` 计算前先校验三角网格闭合（每条边恰好 2 个三角形、方向一致），并使用**有符号**体积而非 `.abs()`。
2. **给三大总装加几何遥测门禁**：每次 `k_bool` 后运行 `ERR_NO_OP_BOOLEAN` 类审计（ΔV=0 或 ΔV 与预期不符即 fail）；在测试里断言**特征数量**（如"门槛梁必须有 ≥6 个圆柱面"）。这一条能直接抓住 §4.4 的 bug。
3. **把探针改成可证伪的断言**：消除 7 处硬编码 `"PASS"`，把 WARN 升级为失败或至少在 CI 中 `exit 1`；把 `boundary_note` 里的每条声明绑定一个断言。
4. **修 §4.4 的坐标约定**：为 `extrude_polygon_exact` 定义并文档化 `(u,v) → (x,y)` 的映射规则（例如永远 `y = x.cross(z)` 并输出到文档），在所有调用处加"包围盒是否符合预期"的断言。
5. **工程卫生**（半天）：`git init` + 首次提交 + `.gitignore(target/, exports/)` + LICENSE + README + CI（`cargo test` + `cargo clippy -- -D warnings`）+ 去掉硬编码 `g:/`。

### P1 — 让"能力"变成真的（1–3 个月）

6. **MCP 工具去伪**：7 个桩要么实现，要么返回明确的 `{"unsupported": true, "reason": ...}`；删除 `default_fallback_snapshot` 在生产路径的使用，或强制在返回值里带 `"source": "mock"`。
7. **布尔与精确性**：把 `tessellator.rs` 里"先 BSP 落地再挂 exact 徽章"改成"exact 成功则用 exact 建实体"，并让 `is_watertight`/体积来自同一套几何。
8. **PCurve 系统化**：至少对回转面/周期面（圆柱/环面/圆）生成 pcurve，并在 STEP 里写 `SURFACE_CURVE`/`SEAM_CURVE`。这是"解析 B-Rep"的必要条件。
9. **装配求解器**：放开全部 DOF、支持 6+ 类配合、做 DOF/过约束分析；STEP 导出改用求解后的位姿。
10. **干涉检测**：补包含判定与共面重叠判定；统一"检测几何 = 导出几何"。
11. **FEA/DFM 接几何**：FEA 从实际 B-Rep 体素化；DFM 规则补正确判据（如孔深用真实轴向而非 bbox-Z）。

### P2 — 让它成为产品（3–6 个月+）

12. **参数化层**：为三大总装引入 spec 结构体 + 设计表 + "改参数后重建并断言关键尺寸"的回归测试。这是"CAD"与"生成脚本"的分界线。
13. **前端重建**：补 postcss、建真实 vitest 套件、接通二进制 IPC 与真实后端、删除 mock 导出器。
14. **Class-A 真做**：用 pcurve 做真正的 UV 裁剪，实现真滚球变半径倒角（现在求解器结果被丢弃）。
15. **文档治理**：交接报告里每个数字都必须可追溯到某个测试断言或产物文件，禁止用 `boundary_note` 承担能力声明。

---

## 9. 定位判断与建议

### 9.1 它到底是什么

- **作为"几何内核研究项目"**：有价值。NURBS 数学、解析曲面表示、STEP 写出、CATIA 集成都是真功夫，代码组织良好，适合作为教学/研究/面试作品。
- **作为"AI 原生 CAD 产品"**：不成立。LLM 链路的核心前提是"工具返回可信几何"，而当前 7/24 工具返回假数据且无标记——这会让 AI 基于假数据自信推理，比"功能少"危险得多。
- **作为"工业级 CAD 内核"**：不成立。布尔是多面体、交付物 98.4% 字节是三角面、87% coedge 无 PCurve。
- **作为"可交接工程"**：不成立。零提交、零 README/LICENSE、零 CI、硬编码盘符。

### 9.2 给项目所有者的三条建议

1. **先做减法，再谈工业级**。目前"24 个 MCP 工具 / 17 项能力 / 三大工业总装"的叙事面太宽，导致每一项都停在演示深度。建议收敛到一个真实可辩护的核心（例如"解析回转体 + 平面-圆柱布尔 + AP242 导出"），把这一条做到工业可验证，其余明确标 EXPERIMENTAL。
2. **把"能打开"换成"能检验"**。CATIA 能打开一个实体，等于零信息量。真正有信息量的是：孔数对不对、壁厚对不对、体积与解析值差多少、装配后孔心是否对齐。把 §4.4 那类检测器接进构建流程，项目可信度会立刻上一个台阶——**而且这些能力项目里已经写好了，只是没接**。
3. **对外表述降一档**。把 `工业级`、`17/17`、`精度高度一致`、`0 干涉` 换成可复现的具体数字（"82 个 AP242 文件，CATIA 全部打开；其中 19 个零件体积与 CATIA 差 >1%，最大 60.5%，原因已定位为 X"）。**披露不利数字不会削弱项目，隐藏它们才会。** 目前最伤的其实不是技术差距，而是 §4.3 里"8.66% 被称作微差"这种措辞——它让整份报告的所有数字都失去可信度。

### 9.3 一句话结论

> **产物可信，指标不可证伪，工程不可交接。**
> 内核是真的（约覆盖商业内核 5–10% 能力面），应用层是几何脚本演示；
> 最需要修的不是几何算法，而是**验收体系**——项目已经具备抓 bug 的工具，只是没把它们接到自己的旗舰模型上。

---

## 附录 A：证据与复现

```bash
# 环境
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"     # rustc 1.99.0 / cargo 1.99.0

# 1) 测试基线（52 passed，约 169 s）
cd /g/newcad && cargo test --workspace -j 4

# 2) 能力探针真实输出（17 条 PASS，但仅 7 条 assert 兜底）
cargo test -p aether-app --test capability_boundary_eval -- --nocapture | grep PROBE_JSON

# 3) Lint 基线
cargo clippy --workspace --all-targets 2>&1 | grep -c '^warning'   # -> 93

# 4) 仓库状态
git log                                    # -> no commits yet
ls .gitignore README.md LICENSE            # -> 全部不存在

# 5) 交付物复核脚本（本报告使用的独立核算，位于 %TEMP%）
#    audit_catia.py   : 三份 catia_import_report 的 status/bodies/体积误差
#    audit_vol.py     : 逐件体积误差排序
#    audit_step.py    : 82 个 STEP 的实体构成（MANIFOLD_SOLID_BREP / FACETED_BREP / PCURVE / 解析面）
#    audit_planar.py  : 纯平面零件统计
```

## 附录 B：关键证据索引（文件:行）

| 结论 | 证据位置 |
|---|---|
| 17 个探针中 7 个硬编码 PASS、10 个 WARN 不失败、仅 7 个 assert | `crates/aether-app/tests/capability_boundary_eval.rs:63,87,108,112,138,147,181,202,229,255,279,283,310,342,346,404,459,471,570,574,635,700,720` |
| `is_watertight` 在 exact 路径为信任字面量 | `crates/aether-kernel/src/exact_tessellator.rs:624`；`exact.outer_shell.is_closed` 由构造器写死 `true`（`exact_brep.rs:881,1087`、`exact_features.rs:473,678,1125`、`mechanical_features.rs:463,999`、`class_a_surf.rs:1499`） |
| 体积由三角网格散度定理 + `.abs()` 计算 | `crates/aether-kernel/src/brep.rs:856-898`（`:889` 取绝对值） |
| 非流形边（3+ 面共用）不算边界 → 可报水密 | `crates/aether-kernel/src/brep.rs:757-759` |
| 布尔结果实体始终来自 BSP，exact 仅作徽章 | `crates/aether-kernel/src/tessellator.rs:244-249` |
| 滚球圆角求解结果被丢弃 | `crates/aether-kernel/src/healing.rs:176-183`（`let _ = RollingBallFilletSolver::solve_variable_radius_fillet(...)`） |
| PCurve 覆盖：131 缺失 / 19 存在 | `grep -r 'pcurve_uv: None' crates/aether-kernel/src` |
| `validate_closed_manifold` 仅 2 处生产调用 | `exact_boolean.rs:1868`、`mechanical_features.rs:1853` |
| 门槛梁 6 孔丢失 + Z 翻转 | `crates/aether-app/src/chassis.rs:455-474`；`crates/aether-kernel/src/exact_boolean.rs:1890-1920`（`y = z.cross(&x)` → (0,0,−1)）；`exports/chassis/chassis_assembly_manifest.json`（CHS-SIL-02：`face_count:6, volume_mm3:14950600.0, bbox z 7..125`） |
| 空操作检测器存在但总装不用 | `crates/aether-mcp/src/introspection.rs:20-26`；`crates/aether-mcp/src/server.rs:205`；`grep GeometryHealthAuditor crates/aether-app/src/*.rs` → 无 |
| 装配全 grounded、1 活动件、2 约束 | `porsche911.rs:1019,1056`；`chassis.rs`（`is_grounded: true`×2、`false`×0）；`mates.rs:86-233` |
| jounce 用的是忽略 world_origin 的解析滑块 | `crates/aether-assembly/src/kinematics.rs:109-203, 206-221`；`chassis.rs:1561-1623` |
| 叶尖扫掠绕 X 轴 → 半径不变 → 恒 0 | `crates/aether-app/src/turbofan_engine.rs:1041-1058` |
| 24 个 MCP 工具：注册与分发 1:1 | `crates/aether-mcp/src/tools.rs:70-256, 258-717` |
| 桩工具示例 | `tools.rs:380-383`（section_cut）、`464-469`（fit_nurbs）、`489-502`（FEA 硬编码 100×20×10）、`555-562`（标准件） |
| Mock 兜底与假几何 | `tools.rs:719-730`（`default_fallback_snapshot` → `DeterministicMockKernel`）；8 个生产调用点 |
| MCP 测试只查"有返回" | `crates/aether-mcp/src/server.rs:152-169` |
| HTTP 单次 64KB 读、CORS * | `crates/aether-app/src/server.rs:134, 148-152, 163` |
| naga 仅静态校验、无 GPU 依赖 | `crates/aether-render/src/pipeline.rs:1-22`；`aether-render/Cargo.toml`（无 wgpu/glium/winit） |
| 前端无 node_modules/postcss、测试 0 用例 | `apps/workbench-ui/`（目录内容）；`package.json`；`src/workbench.test.ts`（`describe|it|test` 计数 0） |
| 端口文档/代码不一致 | `AETHER_CAD_HANDOVER_REPORT.md:77-78`（8787） vs `crates/aether-app/src/main.rs:101`（7878）、`provider.ts:328` |
| 板厚 8–28 mm | `crates/aether-app/src/porsche911.rs:237,293,355,357,420,422,502,545,581,603,861` |
| 尺寸字面量 1546/1279/716 | `grep -c '[0-9]+\.[0-9]+'` on `chassis.rs` / `porsche911.rs` / `turbofan_engine.rs` |
