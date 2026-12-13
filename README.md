# AETHER-CAD

**用文本和参数做机械设计，并把"我算对了"变成机器可判的证据。**

纯 Rust 几何内核（双后端）＋ `.aether` 参数化语言 ＋ 装配/交付工具链 ＋ AI 原生工作台（MCP stdio / HTTP / 确定性 CLI）。

![license](https://img.shields.io/badge/license-MIT-blue)
![rust](https://img.shields.io/badge/rust-1.99.0-orange)
![release](https://img.shields.io/badge/release-v0.1.0-green)
![status](https://img.shields.io/badge/status-engineering--usable%20(manual%20review)-yellow)
![ci](https://github.com/GLFzr/aether-cad/actions/workflows/ci.yml/badge.svg)

> <!-- AUTO:test-counts-inline -->默认构建 **1014** / OCCT 构建 **601** Rust 测试（数据源 `docs/evidence/docs_gate/test_counts.json`，由 Lead 每波门禁更新）<!-- /AUTO:test-counts-inline -->
>
> 两个数字都来自 `test_counts.json`：默认构建是 2026-12-12 在 Windows 上 `cargo test --workspace` 的实测，OCCT 构建仍是 2026-12-07 的门禁快照。`CI` 徽章现在指向真实工作流：首次 hosted run（`b4a8f9c`）五个作业全绿；Linux 侧只证明能构建/链接，产品行为套件按其平台门在 Windows 构建上跑（见 §6）。

---

## 0. TL;DR (English)

- A pure-Rust CAD kernel plus a parametric `.aether` DSL, an assembly/delivery toolchain, and an AI-native workbench (MCP over stdio, HTTP, and a deterministic CLI that emits exactly one JSON document per call).
- Ships what it can prove: STEP/DXF/IGES/STL with read-back re-parse, honest `MANIFOLD_SOLID_BREP` vs `FACETED_BREP` labelling, and a delivery-consistency gate that reconciles snapshot volume, STL divergence integral and STEP re-parse at 1e-6.
- The product-default build links OCCT (true B-Rep fillet/shell/boolean/NURBS); a pure-analytic kernel remains as a library path with closed-form mass properties on prismatic and revolved parts.
- Honest limits, not marketing: no large assemblies, no Class-A freeform surfacing, no contact/plastic/buckling/modal FEA, and a Gate-S register that still lists 34 known wrong answers (15 of them on the product-default build, none silent in the S class).
- Hosted CI runs on GitHub (`ci.yml`); its first green run was `b4a8f9c`. Test counts are machine-generated in the block above — do not trust a hand-typed number anywhere else.

---

## 1. 它是什么 / 不是什么

措辞对齐 [`docs/CAPABILITY_SCOPE.md` §1](./docs/CAPABILITY_SCOPE.md)（对外能力声明的唯一权威来源）；本节不扩大它。

**是什么**

1. **参数化单件建模 ＋ 装配入口子集 ＋ 可自校验多格式交付**的 CAD 内核与 AI 原生工作台。不是玩具 demo：交付前自己读回自己写出的文件，对不上就报错。
2. **双后端、一种构建语义**：产品默认构建走 OCCT（真 B-Rep 圆角/抽壳/布尔/NURBS）；纯解析内核以 `--no-default-features` 作为库路径，对无自由曲面的棱柱/回转件把体积、质心、面积算到闭式解级。（三种构建别混：**产品默认** = 默认 features 含 `occt`；**analytic** = `--no-default-features`；**OCCT crate 套件** = `--features occt`。）
3. **`.aether` 语言是唯一的模型真相**：一段可读文本 → 几何 / 体积 / 质量 / 图纸 / STEP；能进 git、能批量跑、能被 AI 和脚本驱动。CLI 的 22 条命令和 WebUI 读的是**同一个** `LiveAppBackend::dispatch_http`，不是第二套模型。
4. **交付纪律是硬约束**：真 B-Rep 写 `MANIFOLD_SOLID_BREP`，建不成真 B-Rep 的必须写 `FACETED_BREP`；部分成功必须带 `degraded`/warning；空交、零间隙、退化几何一律显式报错，不返回"体积 0 的成功"。
5. **诚实性是可执行的**：Gate-S 负向对照语料（故意问它做不到的事）、`not_covered` 台账、五级门禁（L0–L4）、块内自动数字 + 块外禁写漂移数字（`tools/docs_gate`）。

**不是什么**

1. **不是大装配工具**：没有约束求解器级的装配产品化，大装配（几百上千件）未验证。
2. **不是 Class-A 自由曲面工具**：NURBS 控制网可输入、可参与布尔，但 SSI、通用修剪、偏置、多片拼接不在范围内（`CAPABILITY_SCOPE` §2 S1 仍记"进行中"）。
3. **不是接触/塑性/屈曲/模态/动力 FEA 工具**：`aether-fea` 只有库级线性小变形静力，且**没有产品 HTTP/MCP 通道**——当前没有产品入口。
4. **不是通用 CAD 替代品**：没有 CATIA 原生参数化历史树与 `PUB_AXIS` 约束，没有 CAM/PLM，没有完整 GB/ISO 制图标准库，没有 SE3D/3DXML、Fluent 共节点网格。
5. **不是"零缺陷"**：Gate-S 全量语料里仍有已知错误行为（见 §7）。"产品默认 S 类 lie = 0"只表示**没有静默撒谎的成功**，不表示没有缺陷。

> **三条红线**：① 安全关键件不要直接投产，交付前必须人工核验关键尺寸；② 不要假设它能做自由曲面 / 大装配 / 接触类 FEA；③ 不要把任何一级绿灯当成上一级（`P0=0` 不等于工程安全）。

---

## 2. 长什么样（实机图，全部可从仓库复跑）

**① 模组子装配在 CATIA 里打开的是 AETHER-CAD 导出的 STEP** — 证明"件号即 `PRODUCT` 名"和 `exact` B-Rep：树上是 `BAT-EP-01` / `BAT-INS-01` / `BAT-CELL-01` / `BAT-PAD-01` / `BAT-GRP-01`，不是 `Part1`/`SubPocket` 之类自动名。

![16 芯模组子装配](./docs/assets/battery-module-iso.jpg)

**② 无盖总装：6 个 L1 子装配真的分层** — 树里是 `NAUO_L1_1…6`（模组/箱体/热管理/高压/低压/线束），箱内风扇、汇流排、高压接插件可见；证明装配树不是扁平堆叠，内部件也不是空壳。

![无盖总装](./docs/assets/battery-nolid-iso.jpg)

**③ 带盖整包：869.2×322×254 mm 包络内的封闭交付件** — 统一 STEP（5.59 MB、861 实例）直接进 CATIA，密封、支架、面板接插件都在位。

![带盖整包](./docs/assets/battery-l4-iso.jpg)

**④ 冷板翅片剖面试样** — 从总装做精确布尔派生的放大试样，用来人工量翅片-基板接触与槽深；这是"派生审图物"而不是交互式 Hide/Section（CATIA 的实时剖切无法脚本化，已披露）。

![翅片剖面试样](./docs/assets/battery-fin-specimen.jpg)

**⑤ Workbench UI（离线内嵌在 exe 里，无 Node/无网络）** — 左侧构造时间线（每步体积/水密）、右侧质量属性；注意橙色那两条是**显式不可用**：惯量张量"unknown, not zero"，不会填 0 冒充。

![Workbench UI](./docs/assets/workbench.png)

**⑥ CLI 的 stdout：一条命令恰好一个 JSON 信封** — 两条命令的完整输出，逐字未截断。"这张图"是渲染出来的（`docs/assets/render_cli_card.py`），内容是可复跑的原文。

![CLI JSON](./docs/assets/cli-json.png)

图片清单、原始尺寸、压缩参数与来源路径见 [`docs/ASSETS.md`](./docs/ASSETS.md)。

---

## 3. 快速开始（三条路径，各 ≤5 行）

前置：Rust **1.99.0**（`rust-toolchain.toml` 已钉住）＋ OCCT **8.0.1 rev4** 预编译包（仓库不打包，用 `OCCT_ROOT` 指过去；不设它也能跑解析内核，但 OCCT 桥会静默缺失）。

**路径 A — 图形界面（Windows 双击等价）**

```bash
export OCCT_ROOT='<path-to>/occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
cargo build -p aether-app --release
apps/desktop-shell/aether-workbench.bat      # 固定 127.0.0.1:7878，因为 UI bundle 的 API base 是构建期注入的
```

**路径 B — CLI（AI/脚本的主入口）**

```bash
cargo build -p aether-app
./target/debug/aether-app.exe help --json                                             # 22 条命令 + usage/flags
./target/debug/aether-app.exe eval --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);'
./target/debug/aether-app.exe export stp --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);' --out build/part.stp
```

**路径 C — MCP / AI**

```bash
./target/debug/aether-app.exe mcp-stdio      # JSON-RPC 2.0 over stdio，stdin EOF 时零字节收尾
# 旧写法等价：./target/debug/aether-app.exe --mcp-stdio
# 工具清单与 inputSchema：./target/debug/aether-app.exe capabilities --schema
```

> Windows 控制台先 `chcp 65001`，否则中文 `reason` 会花屏（JSON 字节始终是 UTF-8）。退出码是稳定 API：`0` 成功 / `2` 用法 / `3` 内核拒绝 / `4` 内核故障 / `5` IO。完整契约见 [`docs/CLI.md`](./docs/CLI.md)。

---

## 4. 可核验交付：每个数字都能指到证据

这一块是全项目最强的部分。下表的数字都能在给出的路径里逐字查到；查不到就是文档错了。

| 门 / 机制 | 判据 | 结果 | 证据（可复跑） |
|---|---|---|---|
| **L0 机器门禁** | `audit_spec_cad.py --strict` 退出码 | `P0=0 / P1=0 / P2=0`，exit 0 | `docs/evidence/fsec_battery_verify_20261209/audit_strict_20261212.log` |
| **L1 构建健康** | fmt / clippy / workspace tests | 三项 CLEAN 或全绿（数字见页首自动块） | `docs/evidence/fsec_battery_verify_20261209/gate_full_20261212.log` |
| **L2 结构可信** | 实例 / master / `exact_brep` / 违规 `PRODUCT` 名 | 861 / 63 / `63/63`（faceted 0）/ 0 | [`docs/FSEC_BATTERY_HANDOVER.md`](./docs/FSEC_BATTERY_HANDOVER.md) §四（导出物按 `.gitignore` 不入库，复跑见同文件 §七） |
| **L3 工程正确** | 五维物理核验（防悬空、电气连通、流道密封、电气间隙、包络） | 5 份报告 `passed=true` | [`docs/FSEC_BATTERY_HANDOVER.md`](./docs/FSEC_BATTERY_HANDOVER.md) §三 |
| **L4 交付就绪** | 实机审图 | 26 张 3064×1804 CATIA 截图逐张读图 ＋ 7 个派生 STEP | `docs/evidence/fsec_battery_verify_20261209/L4_REVIEW.md` |
| **Gate-S 诚实性仪器** | 全量负向对照语料 | 303 条用例；产品默认 S 类 lie **0**；总体 lie 34（其中产品默认非 S 15）；解析路径 S 残余 2 | `docs/evidence/gate_s/report_final.json` |
| **交付一致性门** | snapshot 体积 ＝ STL 散度积分 ＝ STEP 重解析 | 1e-6 级三方对账 | `docs/PHASE16_REPORT.md`（WP-S8 条目） |
| **CLI 契约 C1–C8** | 进程内 dispatch ≡ HTTP、导出字节相同、诚实失败、空 PATH 离线、确定性、文档同源 | C1–C8 全 PASS；AI 闭环 T1–T10 10/10 | [`docs/evidence/waves/W10_CLI/REPORT.md`](./docs/evidence/waves/W10_CLI/REPORT.md) |

两个口径必须一起读，否则会误判：

- **"S 类 lie = 0"** 的定义域是**产品默认构建**（`aether-app` 默认 features 含 `occt`）。解析路径还有 2 条 S 类残余（圆角折面近似），逐条在 `PHASE16_REPORT.md` 披露，**不声称清零**。
- **总体 lie 34** 不是"已修好"，是"已披露并映射到 open register"；`fixed_ratio 0.749` 意味着仍有约四分之一被审行为没真修。
- **"861 实例"怎么核**：`exports/` 按 `.gitignore` 不入库（交付物只入库清单与哈希），所以最终态以 **[`docs/evidence/fsec_battery_verify_20261209/manifest_final_20261212.json`](./docs/evidence/fsec_battery_verify_20261209/manifest_final_20261212.json)** 为机器可读快照——861 实例 / 63 master / `63/63` exact / faceted 0 / 统一 STEP 5,589,215 B 且带 sha256 `e20ae534…`；2026-12-11 的 R4.1 前状态（859 / 62 / 1 faceted）另存为 `manifest_snapshot_20261211.json`，两份都留档、不互相冒充。要重生成按 handover §七/§十 跑。

---

## 5. 能力范围：能做 / 有限 / 不做

| 能做（产品默认构建） | 有限（有限定措辞，别外推） | 不做（当前没有，不是"计划中"） |
|---|---|---|
| 参数化棱柱/回转件：拉伸、回转、扫掠、放样、孔/沉孔/阵列、圆角/倒角/抽壳（逐边可行性预检，做不到就说哪条边） | **钣金**：只有单直折弯 ＋ 展开长度/K 因子 ＋ 展开图 DXF，且**只到 assembly crate 的库 API**，DSL/HTTP 产品通道未接线 | 大装配、约束求解器级的装配产品化 |
| 布尔：并/减/交、N 元同轴多孔、多连通体写出；球/锥/环图元；NURBS 控制网**输入**并参与布尔 | **齿轮**：仅标准渐开线（体积 rel 8.8e-7）；斜齿/内齿/齿条/齿根 trochoid/修形不在范围 | Class-A 自由曲面：SSI、通用修剪、偏置、多片拼接、周期节点 |
| **真螺旋牙螺纹**、螺旋扫掠、全局容差体系（逐实体/边容差、传播、按目标容差缝合与残差报告） | **螺纹**：几何是真的，但**体积口径 `not_covered`**（端部相位未对齐 ISO）；变位齿轮体积口径同样 `not_covered` | 接触/塑性/屈曲/模态/动力 FEA |
| 语义选择器（含 `within_sphere` / `within_box` / `normal_parallel`）、变换（平移/旋转/缩放）、TNP 持久 ID（同基数编辑全存活、失配报错不误绑） | **FEA**：`aether-fea` 的 B-Rep 四面体网格线性静力只在**库级**（悬臂算例误差 0.034%），无 HTTP/MCP 通道 | CAM / PLM / 完整 GB-ISO 制图标准库 |
| 交付：STEP(AP242, PMI)/DXF/IGES/STL、2D 图纸（尺寸/标题栏/剖视/HLR）、质量/惯量/质心、设计表多配置、STEP/IGES/DXF 导入并读回 | **装配/机构**：mate/BOM/干涉/DOF/机构动力学在 crate 层可用并已审查，产品入口仍是旧硬编码运动学 | CATIA 原生参数化历史树 / `PUB_AXIS` 约束 / SE3D / 3DXML |
| 标准件库（63 件）、DFM、公差/GD&T/PMI（参与 DFM 与图纸）、装配入口子集（4 种 mate ＋ BOM ＋ 干涉窄相） | **估计器**：圆角最大安全半径是 bbox/跨度**代理**，不是严格 rolling-ball 证明；轴承按包络件交付 | Fluent 共节点体网格、沿面爬电测地线、40 份 PDF 件卡 |
| 三个入口共享同一内核：CLI（22 命令 / 10 种导出通道）、HTTP ＋ 内嵌 WebUI、MCP stdio | **平台**：只有 Windows 产品包；Linux 只验证过构建与测试，没有交付件 | 安装器 / 代码签名 / 自动更新 / 崩溃上报 / TUI |

`not_covered` 的完整清单和逐条解禁条件见 [`docs/CAPABILITY_SCOPE.md` §2](./docs/CAPABILITY_SCOPE.md) 与 [`docs/PHASE16_REPORT.md` §5](./docs/PHASE16_REPORT.md)。

---

## 6. 验证与复现（五条命令，附期望输出）

```bash
# 1) 格式：期望无输出、exit 0
cargo fmt --all -- --check

# 2) Lint：期望 0 warning（-D warnings 下任何 warning 即失败）
cargo clippy --workspace --all-targets -- -D warnings

# 3) 测试：期望 "… passed; 0 failed"（把页首自动块的数字当权威，别抄这里的注释）
RUST_TEST_THREADS=1 cargo test --workspace

# 4) 交付审计：期望 exit 0、P0=P1=P2=0
python .agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py \
  --export-dir exports/fsec_battery --contract docs/spec_contract.json --strict

# 5) CLI 冒烟：期望一个 JSON 信封，kernel=AETHER-KERNEL-L6、status=ok
./target/debug/aether-app.exe health
```

**CI 现状（如实）**：`.github/workflows/ci.yml` 已在 GitHub 上真跑——首次全绿在运行 [48981545191](https://github.com/GLFzr/aether-cad/actions/runs/48981545191)（`b4a8f9c`，五个作业）。**Linux 作业证明的是"能构建 + 能跑不依赖 MSVC 桥的套件"**：NURBS 桥用 MSVC 编译（`cl.exe`/`lib.exe`），齿轮/螺纹/螺旋线见证因此由 `cfg(all(feature = "occt", windows))` 限定在 Windows；FSEC 交付基线与第三方 STEP 导入属于产品（OCCT）构建，同样只在 Windows 构建跑。**产品默认（Windows + OCCT）的完整门禁仍是本地 `tools/fsec_gate.sh --full`**，输出归档在 `docs/evidence/`。

文档自己的数字也过门禁：`python tools/docs_gate/gen.py` 生成块内数字、`python tools/docs_gate/check.py` 校验。"块内数字 ↔ `test_counts.json` 一致"由门禁保证；块外手写的同类数字会被判错——所以本 README 里出现的每个计数都指向具体文件。

---

## 7. 已知边界（不藏着）

1. **Gate-S 仍有 34 条 lie**：产品默认 15 条非 S ＋ 解析路径 19 条；它们**不是已修好**，是逐条披露并映射到 open register。解析路径另有 2 条 S 类残余（圆角折面近似）——产品默认走 OCCT 不受影响，但库级消费者会踩到。
2. **产品接线缺口**：R02/R03 请求级预算端到端、M16 装配/机构产品入口、M17 OCCT-owned 句柄的六个只读通道（HLR/IGES/剖面/连续性/曲率/SDF 返回显式 unsupported）、S09 部分可行圆角的产品级 warning —— 按"库级可用 / 产品未接线"如实区分。
3. **性能**：同轴多孔与长特征链达标；**圆盘多孔族仍超目标**，失败用例保留在 WP-K11 报告里，没有藏。
4. **估计器与工业件**：圆角最大安全半径是代理判据不是证明；轴承按包络件交付，无焊缝/结构分析。
5. **交付形态**：单 exe ＋ `.bat` 启动器；**没有安装器、没有代码签名、没有自动更新、没有崩溃上报**；端口 7878 硬编码在 UI bundle 里（换端口 UI 能开但调不到内核）。
6. **平台**：只有 Windows 产品包；Linux 只有构建与测试的验证记录。
7. **L4 实机审图仍依赖人工读图**（CATIA 截图），没有自动视觉判据；CATIA 的实时剖切动画不可脚本化，所以剖切以**精确布尔派生的 STEP** 交付。
8. **文档会漂移**：这类问题用自动块 ＋ 块外数字扫描压住，但压不住"块内数字本身过期"——`test_counts.json` 没随波次更新时，门禁仍会 PASS 而数字是旧的。已知历史案例写在 `docs/PROJECT_STATUS_20261212.md` §4.4。

---

## 8. 目录结构（12 crates ＋ 2 apps）

| 路径 | 一句话职责 |
|---|---|
| `crates/aether-contracts` | 零依赖跨层契约：快照/诊断 schema（contract v3.7）、Zero-TNP 语义选择器 |
| `crates/aether-math` | 坐标系与单位、2D 草图约束求解（LM ＋ SVD）、NURBS 与微分几何 |
| `crates/aether-kernel` | 混合 B-Rep（精确 manifold ＋ 多面体）、解析特征、全局容差、自愈、HLR 制图、STEP/IGES/DXF/STL/3MF I/O、持久 ID |
| `crates/aether-kernel-occt` | OCCT 后端：真 B-Rep 特征、NURBS 控制网、STEP/IGES 读回、预算与生命周期 |
| `crates/aether-lang` | `.aether` 词法/语法/AST、DAG 求值器、代码改写（选择器、变换、设计表） |
| `crates/aether-render` | 无头 CPU 渲染、构造过程回放、三维视觉差异、WGSL 着色器校验 |
| `crates/aether-assembly` | 装配 mate 求解、DOF/机构、干涉窄相、DFM、钣金、管路、体素 FEA |
| `crates/aether-standards` | 标准件目录（63 件）与参数化配方 |
| `crates/aether-fea` | B-Rep 四面体网格 ＋ 线性静力 FEM（**库级，无产品通道**） |
| `crates/aether-decompiler` | AAG 邻接图分析与特征识别，反推 `.aether` DSL |
| `crates/aether-mcp` | JSON-RPC 2.0 MCP 服务器 ＋ 几何健康审计器 |
| `crates/aether-app` | CLI 入口 ＋ HTTP/二进制网格 IPC 服务器（默认 7878）＋ 装配构建器 ＋ FSEC 电池包流水线 |
| `apps/workbench-ui` | React/Vite 工作台，编译进 exe 的离线 bundle（带 sha256 完整性清单） |
| `apps/desktop-shell` | Windows 双击启动器（单 exe ＋ 无边框浏览器窗口） |

规模参考（2026-12-12 本机实测）：Rust **165961** 行、前端 TS/TSX **52840** 行、**730** commits（`git rev-list --count HEAD`）。这些数字随提交变化，引用前请自己再数一次；`docs/PROJECT_STATUS_20261212.md` 里的 728 是当天的快照。

---

## 9. 贡献与许可

- 想提 bug / 需求：用 [`.github/ISSUE_TEMPLATE/`](./.github/ISSUE_TEMPLATE/) 里的模板，**必须带可复跑命令**（版本、命令、期望 vs 实际、证据路径）。
- 想提 PR：先读 [`CONTRIBUTING.md`](./CONTRIBUTING.md)。硬要求只有一条——**结论必须能被机器判定**：加断言不要用宽松下界，新增能力要同时给判据测试、证据路径和 `not_covered` 说明。
- 安全相关：见 [`SECURITY.md`](./SECURITY.md)（本机优先、默认监听 `127.0.0.1`）。
- 行为准则：[`CODE_OF_CONDUCT.md`](./CODE_OF_CONDUCT.md)。
- 许可：**MIT**，见 [`LICENSE`](./LICENSE)。版权行未改动（如需补充请联系维护者）。
- 版本说明：[`docs/RELEASE_NOTES_v0.1.0.md`](./docs/RELEASE_NOTES_v0.1.0.md) ｜ 变更历史：[`CHANGELOG.md`](./CHANGELOG.md) ｜ 项目现况：[`docs/PROJECT_STATUS_20261212.md`](./docs/PROJECT_STATUS_20261212.md) ｜ 面向新用户：[`docs/PRODUCT_INTRODUCTION.md`](./docs/PRODUCT_INTRODUCTION.md)
