# AETHER-CAD

A pure-Rust hybrid geometric kernel, parametric `.aether` DSL, assembly/simulation toolkit, and AI-native CAD workbench (MCP + HTTP/Binary IPC).

## 当前能力范围（Current Capability Scope）

> **对外措辞以本节为准**；逐条能力边界、8 条临时排除项各自的「解禁条件 / 对应 WP / 措辞何时改 / 当前状态」见
> [docs/CAPABILITY_SCOPE.md](./docs/CAPABILITY_SCOPE.md)（§1 能力声明 + 5 条限制、§2 解禁台账、§3 已查出缺陷）。

AETHER-CAD（Phase 16 收口，2026-12-07）当前是**参数化单件建模 + 装配入口子集 + 可自校验多格式交付**的 CAD 内核与 AI 原生工作台：

- **几何内核（双后端，三种构建）**：产品默认构建走 OCCT（`aether-app` 默认 features 含 `occt`）；纯解析内核以 `--no-default-features`（analytic）作为库路径；`--features occt` 是 OCCT crate 套件。解析后端对无自由曲面的棱柱/回转件把体积/质心/面积算到闭式解级，OCCT 后端提供真 B-Rep 圆角/抽壳/布尔/NURBS。
- **建模与选择**：直孔/沉孔/多边形拉伸/回转、布尔（含 N 元同轴多孔）、阵列、抽壳（解析含孔 B-Rep；OCCT 真 B-Rep）、圆角/倒角（逐边可行性预检 + 显式拒绝或降级）、球/锥/环图元、NURBS 控制网输入、变换（translate/rotate/scale，两后端）、语义选择器（含 DSL `within_sphere` / `within_box` / `normal_parallel` 局部选择）、全局容差体系（每实体/边容差、传播规则、按目标容差缝合与残差报告）、**标准渐开线齿轮 / 螺旋扫掠 / 真螺旋牙螺纹几何**（齿轮体积判据 8.8e-7；螺纹与变位齿轮的体积口径为 not_covered，见 CAPABILITY_SCOPE §2 S3）。
- **交付与验证**：STEP 写出（自校验、多连通体、AP242 PMI、真实读回重解析测试）、STEP/DXF/IGES 导入（外部件走 OCCT 权威读回；不可读/不支持显式 4xx 拒绝，不静默降级）、2D 图纸闭环（尺寸/标题栏/DXF/剖视/HLR）、质量/惯量/密度、设计表/多配置、交付一致性门（snapshot 体积 = STL 散度积分 = STEP 重解析，1e-6 级）、文档数字自动门禁。
- **装配/工业化**：装配入口子集（`part()` + 四种 mate 约束）、BOM（件号/数量/材料/质量）、干涉窄相、DOF 求解器/机构运动学、DFM、公差/GD&T/PMI（参与 DFM 与图纸，AP242 实体）、标准件库、钣金单直折弯与展开图 DXF（**库 API 级，DSL/HTTP 产品通道未接线**）、TNP 持久 ID（同基数编辑全存活、失配报错不误绑）。
- **库级能力（无产品 HTTP/MCP 通道，如实披露）**：B-Rep 四面体网格线性静力 FEA（`aether-fea` crate；悬臂基准 4 个嵌套网格单调收敛、最细级对 Euler-Bernoulli 闭式解误差 0.034%，仅线性小变形静力、常应变/二次元两种单元）。
- **已知边界（不是能力承诺）**：不做大装配、Class-A 自由曲面、接触/塑性/屈曲/模态/动力 FEA；解析模式（库级非默认路径）仍有 Gate-S S 类残余，产品默认构建按真实覆盖结算——两组数字与逐条映射见 `docs/PHASE16_REPORT.md` 与 `docs/CAPABILITY_SCOPE.md`；交付前仍建议人工核验关键尺寸。

> **Project Status**: **Phase 16 收口完成（2026-12-07）**。本轮按 `docs/NEXT_ROUND_PLAN_V3.md` 的 46 个工作包推进，
> 每个 WP 都有实现报告 + 独立无记忆审查 + 可复跑证据；三维构建（产品默认 OCCT / 纯解析 analytic / OCCT crate 套件）
> 的 fmt、clippy、测试与测试名台账全部绿。**唯一权威结论与全部诚实边界见 [docs/PHASE16_REPORT.md](./docs/PHASE16_REPORT.md)**，
> 本块只是摘要、不构成能力承诺；Phase 9–14 的历史实测见 [AETHER_CAD_PHASE9_14_REPORT.md](./AETHER_CAD_PHASE9_14_REPORT.md)。
>
> - **Geometry kernel** — 产品默认 OCCT 后端（真 B-Rep 圆角/抽壳/布尔/NURBS/球锥环）；纯解析后端保留闭式 B-Rep 与闭式解级质量属性；`AutoKernel` 在两后端间按能力路由，解析专属拒绝不会静默回退成错体。
> - **Representation honesty** — STEP 写出必须声明实际表示：真 B-Rep 写 `MANIFOLD_SOLID_BREP`，无法建成真 B-Rep 的写 `FACETED_BREP` + `POLY_LOOP`；部分成功必须带 `degraded`/warning；交付一致性门把 snapshot 体积、STL 散度积分、STEP 重解析三方对账钉在 1e-6 级。
> - **Determinism** — 同源 STEP 字节可复现（`boolean_determinism.rs` 独立进程重跑自证）。
> - **Verification** — <!-- AUTO:test-counts-inline -->默认构建 **819** / OCCT 构建 **471** Rust 测试（数据源 `docs/evidence/docs_gate/test_counts.json`，由 Lead 每波门禁更新）<!-- /AUTO:test-counts-inline -->，`cargo fmt`/`clippy -D warnings` 干净，三构建门禁（`tools/lead_gate/gates.sh`）与 Gate-S 诚实性仪器（`tools/gate_s/`）均可在本机复跑；CATIA V5 实件对读（82 件 demo 装配）保留为 Phase 9–14 的历史证据。
> - **Known / Remaining Boundaries** — 见下方「Known / Remaining Boundaries」小节（逐条对应 `docs/PHASE16_REPORT.md` §5 的 not_covered 清单，不在本块重复全部数字）。

## Workspace Architecture (12 crates + 2 apps)

- `aether-contracts`: Zero-dependency cross-layer contracts, Zero-TNP semantic selectors, snapshot/diagnostic schemas (contract v3.7).
- `aether-math`: Coordinate frames, unit conversion, 2D sketch constraint solver (LM + SVD), NURBS & differential geometry.
- `aether-kernel`: Hybrid B-Rep (`ExactManifoldSolidBRep` + polyhedral `BRepSolid`), analytical features, global tolerance model, healing, HLR drafting, STEP/IGES/DXF/STL/3MF I/O, persistent IDs.
- `aether-kernel-occt`: OCCT-backed kernel — true B-Rep features, NURBS control-net input, STEP/IGES read, budgets/lifecycle, selectors.
- `aether-decompiler`: AAG adjacency graph analysis and feature recognition to `.aether` DSL.
- `aether-assembly`: Assembly mate solver, DOF/mechanism, interference, DFM, sheet metal, piping, voxel FEA.
- `aether-standards`: Standard-parts catalog (63 parts) with parametric recipes.
- `aether-fea`: B-Rep tetrahedral mesh + linear static FEM (library-level; no product channel).
- `aether-lang`: `.aether` DSL lexer, parser, AST, DAG evaluator, and code rewriter (selectors, transforms, design tables).
- `aether-render`: Headless CPU renderer, constructive player, 3D visual diff, and WGSL shader validation.
- `aether-mcp`: JSON-RPC 2.0 MCP server and geometry health auditor.
- `aether-app`: CLI entrypoints, HTTP + 64-byte binary mesh IPC server (default port `7878`), assembly builders (`porsche911`, `turbofan`, `chassis`).

Two frontends live in `apps/`: `workbench-ui` (React/Vite workbench, embedded offline bundle with sha256 integrity manifest) and `desktop-shell`.

## Build & Verification

```bash
# Three-build lead gate (fmt + docs gate + clippy + product-default/analytic/OCCT suites + test-name ledger)
bash tools/lead_gate/gates.sh <wave>

# Honesty instrument (Gate-S): full corpus on the real product + analytic binaries
python tools/gate_s/run.py --full --builds analytic,default --json docs/evidence/gate_s/report_final.json

# Run full workspace tests (product default = OCCT)
cargo test --workspace

# Run lint checks (zero warnings gate)
cargo clippy --workspace --all-targets -- -D warnings

# Start HTTP + Binary IPC server (default port 7878)
cargo run -p aether-app -- --serve 7878

# Start MCP stdio server
cargo run -p aether-app -- --mcp-stdio

# Generate assembly STEP exports into ./exports/
cargo run -p aether-app -- --build-porsche911
cargo run -p aether-app -- --build-turbofan
cargo run -p aether-app -- --build-chassis
```

## CLI（`aether-app <command>`：AI 原生操作面）

同一个 `aether-app` 二进制既是 HTTP/WebUI 服务器，也是**确定性 CLI**：每条命令在进程内直接调用 `LiveAppBackend::dispatch_http`（无端口、无网络栈），所以 CLI 与 WebUI 读的是**同一份**内核 JSON——不是第二套模型。完整契约（命令表、JSON 信封、退出码、AI 调用序列、能力边界）见 **[docs/CLI.md](./docs/CLI.md)**；`help --json` 是机器可读的命令目录，与文档由 `crates/aether-app/tests/wp_w10_cli_docs.rs`（C8）逐字对账。

```bash
# 发现
aether-app help --json          # 22 条命令 + usage/flags/phase
aether-app capabilities         # 29 个 MCP 工具（--schema 带 inputSchema）
aether-app version              # 版本 + 信封 schema_version（当前 "1.0"）

# 建模 → 检查 → 交付 → 回读
aether-app eval   --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);'
aether-app steps  --source '<同一段源>'
aether-app mass   --source '<同一段源>' --density 2700
aether-app export stp --source '<同一段源>' --out build/part.stp
aether-app import step build/part.stp
```

- **输出纪律**：stdout 恰好一个 JSON（默认 compact，`--pretty` 给人），日志走 stderr，二进制只走 `--out`/`--stdout`；`--out` 先写临时文件再原子改名，失败不留半截文件。
- **退出码**（稳定 API）：`0` 成功 / `2` 用法错误 / `3` 内核拒绝 / `4` 内核故障 / `5` IO 错误；失败信封里的 `error.reason` 是内核原句逐字透传。
- **`script <file.json>`**：一个进程里按序跑多条命令、共享同一内核工作区（`anchors add` 之后能读到；两个独立进程做不到）。
- **发布形态**：仍是单 exe；发布时另附一份同字节的 `aether.exe` 副本，便于 `aether eval …` 这样的直接调用（`argv[0]` 不参与判断；副本由发布流程复制，仓库内无打包脚本）。**双击入口不变**：`apps/desktop-shell/aether-workbench.bat` 依旧执行 `--serve 7878 --ui --open` 打开 WebUI。
- **未做**：TUI（按 `docs/CLI_PLAN.md` §11 Q4a 单独立项）、`mcp-batch`、`--session-dir`、shell 补全（逐条见 `docs/CLI.md` §9）。

## Known / Remaining Boundaries（Phase 16 收口的未覆盖项，逐条见 `docs/PHASE16_REPORT.md` §5）

- **解析模式（analytic，库级非默认路径）仍有 Gate-S S 类残余**：产品默认（OCCT）构建按真实覆盖结算；两组数字、逐条 case 映射与负责 WP 写在 `docs/PHASE16_REPORT.md`，不得用「产品 0」掩盖解析侧残余。
- **R02/R03 请求级预算**：库层已有 wall-clock 预算与部分结果+错误语义，但端到端产品接线未完成（记录为缺口）。
- **M16 装配/机构产品接线**：`aether-assembly` 的 DOF/机构能力在 crate 层可用并已审查，产品 HTTP/MCP 入口仍为旧硬编码运动学。
- **M17 OCCT-owned 句柄的六个只读通道**：按契约 D9/D10 的单向桥语义，OCCT 固有句柄上的 HLR/IGES/剖面/连续性/曲率/SDF 目前返回显式的 unsupported（不是静默错误）。
- **M20 性能**：同轴多孔族与长特征链已达标；圆盘多孔族的耗时仍超目标（实测数字与失败用例见 WP-K11 报告，作为残余缺陷保留，不在本文件重复）。
- **M25 工业件**：轴承按包络件交付，无焊缝/结构分析。
- **圆角可行性估计**：`estimate_max_safe_fillet_radius` 是 bbox/跨度代理，不是严格 rolling-ball 证明（报告已披露）。
- **S09 产品级自愈接线**：部分可行圆角的 warning 通道在 crate 层打通，产品级路径仍有残余（记录为缺口）。
- **库级能力**：B-Rep 网格 FEA 无产品通道；钣金只支持单直折弯展开；齿轮/螺纹以本轮交付状态为准（见 `docs/PHASE16_REPORT.md` 的 WP-I8 条目）。
- **NURBS**：输入/精确 NURBS 曲面/布尔与体积已交付；SSI、通用修剪、偏置、Class-A、周期节点、多片拼接不在本轮范围（逐条 not_covered 见 WP-K8 报告）。
- **容差体系**：内核级容差模型/传播/缝合已交付；OCCT 逐实体容差与逐缝记账受 `cadrum` API 限制不可得（报告 accounting=unavailable，不填 0 谎报）。
- **Gate-S 口径**：硬门以产品默认构建的 S 类 lie 为准；总体 lie 数（含非 S 类与既有 open register 条目）单独列在最终报告里，不混用。

## License

Licensed under the [MIT License](./LICENSE).
