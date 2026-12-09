# AETHER-CAD · Phase 17 全量交接文档（GUI 重构 + W9 真实交互修复 + W10 CLI 计划）

> 读者：下一任 Lead / 维护者 / 审查者。
> 目标：读完这一份，能在 30 分钟内接手，知道**现状是什么、怎么跑、怎么验、坑在哪、下一步做什么**。
> 时间线：Phase 17（GUI 深改）已完成并过门禁；W9（真实交互审查与顶栏遮挡修复）已完成并过门禁；
> W10（CLI-first，去 WebUI）**只有计划、没有实现**。
> 本文写于 2026-12-09，基线 commit `60d16eb`。

---

## 0. 一页速览（TL;DR）

| 项 | 值 |
| --- | --- |
| 分支 / HEAD | `master` / `60d16eb`（计划文档提交） |
| 工作树 | **干净**（tracked 变更 0；仅 12 个 `docs/evidence/plan_review/*.log` 未跟踪且**有意不提交**） |
| Rust 测试 | 产品默认 **819** / OCCT crate **471** / 纯解析 **644**（`docs/evidence/docs_gate/test_counts.json`） |
| UI 测试 | **551/551**（66 文件，vitest） |
| 门禁 | `tools/lead_gate/gates.sh W9` → **ALL_GATES=1**（fmt/clippy×2/docs/test×3 全 0，`docs/evidence/waves/W9/gates.summary`） |
| 离线交付门 | `wp_i5_offline_ui` **8/8**（空 PATH 启动真实 exe 并抓取全部资源） |
| 产物 | `target/release/aether-app.exe`（28,481,536 B，2026-12-09 04:21）；内嵌 bundle `apps/workbench-ui/dist/assets/index-CEBK9Qyi.js` |
| 运行中 | `aether-app.exe --serve 7878 --ui`（PID 98264，`http://127.0.0.1:7878/` 返回 200） |
| 门禁口径 | 三构建：产品默认 OCCT / analytic（`--no-default-features`）/ OCCT crate 套件；外加 UI 五段流水线 |
| 下一步 | **W10 CLI-first**（计划已冻结，见 `docs/CLI_PLAN.md`）；待用户拍板 4 个决策后从 W10.1 开工 |

---

## 1. 项目定位（先建立正确心智模型）

AETHER-CAD = 纯 Rust 几何内核（OCCT + 解析双后端）+ `.aether` 参数化 DSL + 装配/检查/交付工具链
+ 一个 **操作工作台**。要区分三个层次：

1. **内核**（`aether-kernel` / `aether-kernel-occt` / `aether-lang` / `aether-mcp` …）：唯一事实源。
   DSL 文本进、快照（体积/曲面/网格/拓扑/质量属性）+ 导出文件出。
2. **产品进程**（`crates/aether-app`）：单个 `aether-app.exe`，同时是
   - HTTP/JSON-RPC 服务器（`LiveAppBackend::dispatch_http`，`server.rs:30` 是唯一接缝），
   - 内嵌 UI 的宿主（Vite 产物经 `include_bytes!` 编入，`build.rs` + `ui.rs`，`prebuilt.integrity.sha256` 绑定字节），
   - 离线 launcher 与桌面壳代用品（Chrome/Edge `--app=` 窗口，WP-I5 决策）。
3. **前端**（`apps/workbench-ui`）：React 19 + TS strict + Vite 6 + Tailwind 3.4 + zustand + three.js。
   **它是 Web UI**——这点被明确记录并接受（见 §16 决策台账 D-050 / WP-I5）；
   W10 计划正是要给它加一个"不依赖浏览器的 AI 原生 CLI 面"。

端口固定 **7878**：前端 bundle 在 Vite 构建时把 `VITE_BACKEND_URL=http://127.0.0.1:7878` 编进去；
换端口页面能加载但内核调用仍打 7878（`main.rs` 会显式警告）。详见 `apps/desktop-shell/README.md`。

---

## 2. 仓库结构地图

```
G:\newcad
├── crates/                     12 个 crate
│   ├── aether-contracts        跨层契约（快照/诊断/选择器 schema，零依赖）
│   ├── aether-math             标架/单位/2D 约束求解/NURBS
│   ├── aether-kernel           解析 B-Rep + 特征 + 容差 + HLR + STEP/IGES/DXF/STL/3MF I/O
│   ├── aether-kernel-occt      OCCT 后端（真 B-Rep、NURBS、导入、预算/生命周期）
│   ├── aether-lang             .aether lexer/parser/AST/DAG 求值/rewriter
│   ├── aether-decompiler       AAG 反编译 STEP → DSL
│   ├── aether-assembly         mate/DOF/干涉/DFM/钣金/管路/体素 FEA
│   ├── aether-standards        标准件库（63 件）
│   ├── aether-fea              B-Rep 四面体网格 + 线性静力 FEM（仅库级）
│   ├── aether-render           离屏渲染（wgpu 可选）/PNG/视觉 diff/构造动画
│   ├── aether-mcp              MCP 服务器与 **29 个工具**（tools.rs）
│   └── aether-app              产品进程：HTTP 服务器 / UI 宿主 / 装配构建器（见 §1）
├── apps/
│   ├── workbench-ui            React 工作台（src/…，dist 为 force-tracked 预构建产物）
│   └── desktop-shell           offline launcher（aether-workbench.bat + README 决策记录）
├── tools/
│   ├── ui_gate                 UI 交付流水线（tsc→vitest→vite build→manifest→exe→离线门）
│   ├── lead_gate               三构建门禁（gates.sh，产出 ALL_GATES）
│   ├── docs_gate               文档数字块/必需块/勘误门禁（check.py）
│   ├── gate_s                  Gate-S 诚实性仪器
│   └── ui_audit                **W9 真实浏览器交互审查驱动**（cdp.mjs / os_click.ps1 / plans / verify_final.sh）
├── docs/                       见 §10 索引（含本文、CLI_PLAN、GUI_*、PHASE16_*、CAPABILITY_SCOPE）
└── docs/evidence/              gui_research / gui_waves(WP-G0..G6,W8,W9) / waves(W1..W9 门禁)
```

---

## 3. Phase 17 做了什么（GUI 深度重构，已完成）

计划：`docs/GUI_OVERHAUL_PLAN.md`；设计系统：`docs/GUI_DESIGN_SYSTEM.md`；
总结报告：`docs/GUI_OVERHAUL_REPORT.md`；研究：`docs/evidence/gui_research/01..05`（现状审计、macOS HIG、
工业 CAD 交互范式、构建链、内核能力矩阵）+ 改造前截图 `00_before_current_ui_2026-12-08.png`。

工作包（每个都有 `docs/evidence/gui_waves/WP-G*/REPORT.md` + `REVIEW.md` + logs）：

| WP | 内容 |
| --- | --- |
| G0 | 设计令牌（明/暗）、Tailwind 语义主题、29 个 a11y 原语、i18n zh-CN/en、AppProviders |
| G1 | 应用外壳：26px AppBar + 26px MenuBar + 44px CommandBar + 左/右/底 dock + 状态栏、布局记忆、响应式折叠 |
| G2 | 命令层与快捷键：命令注册表/目录（80 条）、⌘K 面板、命令总线、快捷键作用域、上下文命令 |
| G3 | 视口引擎重写：SceneManager/Camera/Picker/Materials/Clipping/Overlays/ViewCube/HUD、测量与剖切 |
| G4 | 特征树编辑器 + 时间线：回滚/预览/失败节点重试、DSL 语句边界截断、UTF-8 索引正确性 |
| G5 | 检查器与参数面板：面/边元数据、质量属性、参数草稿/提交、诚实缺省值 |
| G6 | 交付/诊断/能力面：导出、导入向导、交付中心、诊断中心、能力清单（29 工具/7 边界） |
| 集成 | `WorkbenchViewport`（G3 挂载 + 命令宿主注册）、`WorkbenchRuntime`（面板/命令层/对话框）、`?sample=plate` 深链 |

Phase 17 期间修复的审查 P0/P1 全部记录在 `docs/GUI_OVERHAUL_REPORT.md §7`（含 G2 键盘映射、G4 语句边界、
G6 重试幂等/导入重置、G3 测量语义等）。**最终 UI 测试 540 →（W9 后）551**。

---

## 4. W9：真实交互审查与顶栏遮挡修复（已完成的现场缺陷）

### 4.1 用户报告

> 「实际点击每一个顶栏按键都会被挡住，为了诸如此类的问题，派子代理真实全面交互并逐个截图审查。」

### 4.2 根因（已用机器证据钉死）

顶栏三行（AppBar / MenuBar / CommandBar）都是 `position:relative; z-index:10` 的**层叠上下文**，
而 `Popover/Menu/Select` 把面板渲染成触发钮的 `absolute` 子节点 —— `z-popover:40` 只在上下文**内部**生效，
于是面板被 DOM 顺序更靠后的 `commandbar`、`left-dock`、`right-dock`（同为 z=10）整块盖住：
**面板 DOM 里打开了，用户看不见也点不到**。

修复前实测（`elementFromPoint(面板中心)`）：

| 控件 | 面板 rect | 命中的遮挡者 |
| --- | --- | --- |
| 菜单栏「文件」 | (2,47,176,124) | `right-dock` 里的 `empty-state` |
| AppBar「更多」 | (1260,27,176,288) | `right-dock` 里的 `empty-state` |
| AppBar「信息」 | (1142,27,268,108) | `commandbar` 内的 div |

### 4.3 修复

新增 `apps/workbench-ui/src/components/primitives/overlayLayer.tsx`：
`#aether-overlay-root`（body 层，fixed/z-popover/pointer-events:none）+ `OverlayPortal` +
`useAnchoredPanel`（触发器实时 rect、翻转/夹取、滚动跟随）；`Popover/Menu/Select` 全部 portal。
详见 `docs/evidence/gui_waves/W9/DEFECT_REPORT.md`。

### 4.4 审查发现的 9 类缺陷 → 全部修复并复验

| 编号 | 缺陷 | 修复要点 |
| --- | --- | --- |
| C0 | 顶栏浮层被层叠上下文盖住（用户报告） | portal 浮层宿主（上表） |
| R1 | 修复引入的回归：浮层首帧 `visibility:hidden` 使自动聚焦失败 → Esc/↑↓ 失效 | 首帧改 `opacity:0`（可聚焦），显式 `opacity:1` |
| R2 | 6 个建模命令必失败：生成非法 DSL `let b = a \|> op()` → 内核 422 | 新增 `findLastPipeline`/`appendPipelineStep`：feature 追加到**最后一条管线**；primitives 仍新建 let；nurbs 默认改可行 3×3 控制网 |
| R3 | 内核 4xx 被误报「连接失败」 | `syncWithBackend` 按 `normalizeAetherError` 分类；`BackendError.status` 归为 http；4xx/JSON-RPC 保持 `live` |
| R4 | 菜单「检查 > 参数」死项（点了无反应） | 新增 `features/inspector/store/tabStore.ts` 频道 + InspectorPanel 订阅 + host `requestTab("params")` |
| R5 | ⌘K 面板「布尔…（并/减/交）」静默关闭 | `CommandPalette.run()` 检测命令是否重新发布面板：保留并收窄查询 |
| F1 | 视口左下工具条 17 按钮被命令行整块覆盖 | `--viewport-line-editor-offset:30px` 抬升 HUD 工具条 |
| F2 | `.hit-area::after` 隐形热区逃逸，一个按钮盖住整条工具条 | `.hit-area{position:relative}` 收回热区 |
| F3 | 视口右键菜单未 portal，被 `overflow:hidden` 裁切 | `OverlayPortal` + `fixed` + 视口夹取 |
| P 类 | 状态胶囊 8px 挤压 16px 图标；dock 禁用钮无原因；960px 不折叠；nurbs 默认不可行 | pill `h-6/h-7`；disabled 保留指针事件并给 title 原因；折叠阈值 `<=960`；见 R2 |

### 4.5 W9 复验数字（最终构建 `index-CEBK9Qyi.js`）

- 顶栏 32 个可选控件真实点击 **32/32 delivered**，0 blocked；所有面板 `position=fixed/z=40/hitsSelf=true`；
- 键盘：打开菜单焦点进面板、↓ 移动、Esc 关闭归还焦点；
- 6 个建模命令各自在干净示例上成功（hole/fillet/shell/chamfer/mirror 5/6 步，surface 5/7 步）；
- 422 后胶囊仍 `LIVE`、正文无「连接失败」；检查>参数切到参数页；⌘K「布尔」收窄为三项；
- HUD 14 个按钮 `hitSelf` 全 true；右键菜单边缘打开全可见可点；960px 自动折叠（视口 904px）；
- **真实窗口 + OS 级鼠标**（Chrome `--app` 最大化，175% 缩放）：5/5 送达、菜单可见、OS 点「深色」端到端生效。

审查方法/协议：`W9/AUDIT_PROTOCOL.md`；四代理报告：`W9/A1_appbar/`、`A2_menubar/`、`A3_commandbar/`、`A4_panels/`；
汇总：`W9/INTERACTION_AUDIT_SUMMARY.md`；关键截图：`W9/key_shots/`（8 张）。

---

## 5. 当前 UI 架构速查（要改 UI 必读）

**布局**（`apps/workbench-ui/src/layout/`）：
`AppShell`（数据属性 `data-stage`/`data-docks-auto-collapsed`）→ `AppBar`(26px) → `MenuBar`(26px) →
`CommandBar`(44px/26px 折叠) → `workspace`（左 dock / `WorkbenchViewport` / 右 dock）→ `StatusBar`(24px)。
z 轴：`--z-chrome:10`（三行 + docks）、`--z-popover:40`（**浮层宿主**）、`--z-modal:50`、`--z-toast:60`、`--z-tooltip:70`。
**任何新的浮层/弹出面板必须走 `overlayLayer.tsx`**，不要再用 `absolute z-popover`（W9 的教训）。

**命令层**（`src/commands/`）：`catalog.ts`（80 条命令 id/别名/参数/禁用原因）、`registry.ts`（注册/解析状态/搜索）、
`CommandPalette.tsx`、`overlays.ts`（palette/help/about 唯一状态源）、`apply.ts`（唯一写文档入口）、
`dsl.ts`（算子表 + 插入计划，**W9 R2 的追加语义在这里**）、`host.ts`（能力宿主注入）、`feedback.ts`（toast）。
**快捷键**：`src/shortcuts/keys.ts`（平台感知 chord）+ `useShortcuts.ts`（作用域）。

**视口**（`src/features/viewport/`）：`Viewport3D`（WebGL + 上下文菜单 + HUD 接线）、`engine/`（SceneManager、CameraController、
Picker、Materials、Clipping、Overlays、ToolRegistry、ViewportEngine）、`ViewportHUD`、`ViewCube`、`hostAdapter`。
**集成**（`src/integration/`）：`WorkbenchViewport`（G3 挂载 + `setCommandHost`）、`WorkbenchRuntime`
（面板注册、命令层、对话框、`SAMPLE_PLATE_SOURCE`、`?sample=plate`）。

**样式**：`src/styles/tokens.css`（唯一设计令牌源，含 `--space-*` 2px 标度）、`tailwind.config.js`（语义 alias）、
`src/components/primitives/`（29 个原语，含 `overlayLayer`、`Menu/Popover/Select/Tooltip`、`StatusPill` 等）。
**注意**：`h-4` = 8px（不是 Tailwind 默认 16px），`h-6`=16、`h-7`=20 —— W9 胶囊 bug 就来自这里。

**交付/诊断**（`src/features/{delivery,import,diagnostics,capabilities}/`）：导出、导入向导、交付中心、诊断中心、能力清单。

---

## 6. 构建与运行手册

### 6.1 环境（这台机器）

| 工具 | 路径 / 注意 |
| --- | --- |
| node | `C:/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin/node.exe`（不在 PATH） |
| pnpm | `.../dependencies/pnpm/bin/pnpm.mjs`（必须用上面的 node 执行，且 node 在 PATH 里） |
| cargo | `C:/Users/zsfzr/.cargo/bin/cargo.exe`（可用 `export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"`） |
| python | `.../dependencies/python/python.exe`（Pillow 可用，用于证据裁剪） |
| OCCT | `export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'` |
| CARGO_TARGET_DIR | **必须 unset**（后台 shell 可能继承 `G:/newcad/target/analytic`，会把 exe 编到错目录） |
| 浏览器 | Chrome 158（`C:\Program Files\Google\Chrome\Application\chrome.exe`）、Edge 均在 |
| 显示器 | 3200×2136 物理 / 175% 缩放（CSS 1829×1221）；`--app` 窗口最大化 |

### 6.2 三种测试口径（与门禁一致）

```bash
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"
PNPM="C:/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

# UI：类型 + 单测
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
node "$PNPM" --dir apps/workbench-ui exec vitest run          # 期望 551/551

# Rust：三构建门禁（唯一权威脚本）
bash tools/lead_gate/gates.sh W10                             # 产出 docs/evidence/waves/W10/gates.summary
                                                              # 期望 ALL_GATES=1（fmt/clippy×2/docs/test×3）
# 文档数字门禁
python tools/docs_gate/check.py                               # 期望 RESULT: PASS
```

### 6.3 UI 交付流水线（改前端后必须跑）

```bash
bash tools/ui_gate/pipeline.sh            # tsc → vitest → vite build → 重生成 manifest →
                                          # cargo build -p aether-app --release → wp_i5_offline_ui 8/8
bash tools/ui_gate/pipeline.sh --ui-only  # 只跑前端 + manifest（快速内循环；不会更新 exe）
```

要点：
- `apps/workbench-ui/dist/**` 是 **force-tracked 预构建产物**，由 `prebuilt.integrity.sha256` 绑定字节；
  不要手改 dist，必须走 pipeline 重生成；
- `.gitattributes` 对 `dist/**`、`prebuilt.integrity.sha256`、W9 PNG 都是 `-text`（防止 CRLF 破坏字节）；
- 跑 pipeline / cargo build 前**必须先停掉正在运行的 aether-app.exe**（Windows 文件锁会报 `os error 5`）：
  `taskkill //IM aether-app.exe //F`。

### 6.4 运行产品

```bash
# 后端服务 + 浏览器窗口（开发/交付同一条路径）
target/release/aether-app.exe --serve 7878 --ui
# 或双击 apps/desktop-shell/aether-workbench.bat（= --serve 7878 --ui --open）
# 浏览器直开：http://127.0.0.1:7878/   （?theme=light|dark，?sample=plate 载入真实内核示例）
```

`--open` 会用 Edge/Chrome `--app=` 打开无地址栏窗口；无 Chromium 家族浏览器时回退默认浏览器。

### 6.5 停机与重启

```bash
taskkill //IM aether-app.exe //F
# 重启：先确认 7878 已释放，再启动；端口被占时 UI 会显示 "Cannot reach AETHER kernel"
```

---

## 7. 测试与门禁现状（数字来源）

| 套件 | 数字 | 来源 |
| --- | --- | --- |
| Rust 产品默认（OCCT） | **819** | `docs/evidence/docs_gate/test_counts.json`（Lead 用 `gates.sh` 的 `--list` 实测覆盖） |
| Rust OCCT crate 套件 | **471** | 同上 |
| Rust 纯解析 analytic | **644** | 同上 |
| UI vitest | **551 / 66 文件** | W9 `DEFECT_REPORT.md §9` + `pipeline.sh` 输出 |
| 离线打包门 | **8/8** | `crates/aether-app/tests/wp_i5_offline_ui.rs` |
| 三构建门禁 | **ALL_GATES=1** | `docs/evidence/waves/W9/gates.summary` |
| 文档门禁 | **PASS** | `tools/docs_gate/check.py` |
| UI token/令牌门（如有改动设计令牌） | `tools/ui_gate/check_ui_tokens.py --strict` | 见 `tools/ui_gate/` |

**更新 test_counts.json 的流程**：每次 `gates.sh` 跑完，`docs/evidence/waves/<wave>/list_*.now` 是实测清单；
把三个构建的 `test result: ok. N passed` 数字写入 `test_counts.json`（并更新 `source`/`updated_at`），
否则 docs_gate 的 AUTO 数字块会与实测不一致。README/CAPABILITY_SCOPE 的数字块由 `tools/docs_gate/gen.py` 生成。

---

## 8. 证据与档案索引

| 路径 | 内容 |
| --- | --- |
| `docs/evidence/gui_research/01..05` | Phase 17 深度调研（现状审计 / macOS HIG / CAD 交互 / 构建链 / 内核能力矩阵） |
| `docs/evidence/gui_waves/WP-G0..G6/` | 各 WP 的 `REPORT.md` + `REVIEW.md` + logs |
| `docs/evidence/gui_waves/W8/screenshots/` | 改造后 6 张多分辨率明暗截图 |
| `docs/evidence/gui_waves/W9/` | **W9 全部证据**：`AUDIT_PROTOCOL.md`、`DEFECT_REPORT.md`、`INTERACTION_AUDIT_SUMMARY.md`、A1–A4 报告、`key_shots/`、原始 scan/click/seq（体积大，见 §12） |
| `docs/evidence/waves/W9/` | 门禁 `gates.log` / `gates.summary` / `list_*.now` / `test_names_*.now` |
| `docs/evidence/waves/W1..W8/` | 历史门禁与测试名台账 |
| `docs/GUI_OVERHAUL_REPORT.md` | Phase 17 总结与剩余 P2 清单 |
| `docs/CLI_PLAN.md` | **W10 CLI-first 深度计划（本轮唯一新增交付物）** |
| `docs/PHASE16_HANDOVER.md` / `PHASE16_REPORT.md` | Phase 16 及更早的完整交接与能力边界 |

`docs/evidence/plan_review/*.log`（12 个）是未跟踪的历史调试日志，**有意不提交**，不要打包/删除。

---

## 9. 工具链速查

### 9.1 门禁

```bash
bash tools/lead_gate/gates.sh <wave>        # 三构建门禁；结果 docs/evidence/waves/<wave>/
python tools/docs_gate/check.py             # 文档数字/必需块/勘误
bash tools/ui_gate/pipeline.sh[ --ui-only]  # UI 交付流水线
```

### 9.2 W9 真实交互审查工具（`tools/ui_audit/`）

零 npm 依赖，Node 24 全局 `fetch`/`WebSocket` 驱动 Chromium：

```bash
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"

# 1) 命中测试（elementFromPoint + 遮挡链），产出 scan.json + 每控件截图
node tools/ui_audit/cdp.mjs scan --scope appbar,menubar,commandbar --out <dir>

# 2) 逐个真实点击（CDP 真实输入；--each-reload 每个控件前重载）
node tools/ui_audit/cdp.mjs click --scope appbar,menubar --each-reload --out <dir>

# 3) 复合交互脚本（click/wait/shot/overlay/eval/key/type/rclick/scroll，可带 expect）
node tools/ui_audit/cdp.mjs seq --plan tools/ui_audit/plans/verify_focus_final.json --out <dir>

# 4) 附着真实窗口（--attach 不启动浏览器）+ OS 级点击（--real-pointer）
node tools/ui_audit/cdp.mjs click --attach --mode app --port 9445 \
  --scope appbar --real-pointer --out <dir>

# 5) 整套回归（6 个命令 + 焦点/参数/⌘K/422/右键/HUD/顶栏 32 点击 + 3 档宽度扫描）
bash tools/ui_audit/verify_final.sh
```

关键字段：`scan.json[].hitContainsSelf`、`click.json[].click.delivered`、
`overlayDiag[].hitsSelf`（面板中心是否命中面板自身）——**"DOM 里存在" ≠ "用户看得见"**。
`--scope` 支持任意 CSS 选择器；`os_click.ps1` 是 DPI-aware 的 Windows SendInput 脚本。
产出目录会在 `.gitignore` 里被忽略（W9），报告与 `key_shots` 例外。

---

## 10. 已知限制 / 遗留缺陷（诚实清单）

### 10.1 W9 遗留（不阻断，已记录）

1. **i18n 未全量合并**：切 English 后部分面板标题仍中文（左 dock「特征树/代码」、右 dock「属性/参数」、视口提示）。
2. **stage 只是上下文位**：切换 建模/装配/检查/交付 只改状态属性与高亮，未驱动视口/面板内容。
3. **特征树失败节点**：回滚到最近好步后 `tree-failure-node` 仍保留（`lastError` 不随回滚清除）。
4. **ViewCube 背面**：后/左/底三面 `role=button` 但被前向面几何遮挡（3D 语义正常，建议 aria-hidden）。
5. **无法在 headless 验证的项**：画布点选面/边（2 次 0 选中，需带 GPU 复测）、框选 Alt+拖拽、
   原生文件选择器系统对话框、原生 title tooltip 可视性。
6. **既有 G3/G6 P2**：ViewCube 拖拽、剖切上限、测量清除按钮、面板 resize 记忆等，见 `GUI_OVERHAUL_REPORT.md §7`。

### 10.2 架构性限制（已知并接受）

- 不是原生桌面应用：`--app` 浏览器窗口带原生标题栏，无系统菜单栏/`-webkit-app-region`；
  页面内菜单栏是自绘心智仿真（D-050 决策：不在页面里伪造 macOS 红绿灯）。
- 端口固定 7878；离线安装依赖机器上的 Chromium 家族浏览器（有默认浏览器回退）。
- 单实例、单用户、无服务化；内核单线程冷启动（每次进程新建内核）。

### 10.3 不提交/易踩的文件

- `docs/evidence/gui_waves/W9/` 原始截图约 **142 MB 在磁盘上**，`.gitignore` 只提交报告/摘要/`key_shots/`；
  `git status` 干净不代表这些文件不存在；清理磁盘时不要删 `key_shots` 与报告。
- `.tmp` / `*.log` 全局忽略；但 `docs/evidence/**/*.log` 被显式重新包含（证据日志要提交）。

---

## 11. 环境 / 构建 / 运行坑（踩过的都在这）

| # | 坑 | 现象 | 解法 |
| --- | --- | --- | --- |
| 1 | `CARGO_TARGET_DIR` 继承 | exe 编到 `target/analytic`，桌面快捷方式还是旧 exe | 每条 cargo 命令前 `unset CARGO_TARGET_DIR`（`pipeline.sh` 已处理） |
| 2 | 运行中 exe 文件锁 | `failed to remove file … os error 5` | 先 `taskkill //IM aether-app.exe //F` |
| 3 | 缺 OCCT_ROOT | 链接成功但 NURBS/STEP 桥静默缺失 | 确认日志 `NURBS bridge built`；pipeline 会拒绝无声构建 |
| 4 | node 不在 PATH | `pnpm` 报 `'node' 不是内部或外部命令` | `export PATH=.../node/bin:$PATH` |
| 5 | MSYS bash 无 `tee` | pipe 里静默失败 | 用重定向 + `tail`/`grep`（pipeline 已改） |
| 6 | 浏览器/DPI 假象 | 截图只截到屏幕一部分，误以为面板"没渲染" | 用 DPI-aware 截图（`os_click.ps1 -MeasureOnly`/PowerShell+SetProcessDPIAware），见 W9 `realwindow/` |
| 7 | headless WebGL | three.js 视口空白/报错 | 参数 `--use-gl=angle --use-angle=swiftshader --enable-unsafe-swiftshader`（cdp.mjs 已内置） |
| 8 | 端口占用 | UI 显示 "Cannot reach AETHER kernel" | 释放 7878；不要换端口（bundle 里写死） |
| 9 | 修改 UI 忘重建 dist | 产品还是旧界面 | 跑 `tools/ui_gate/pipeline.sh`（会重编 exe + 离线门） |
| 10 | 改源码但没跑门禁 | 测试名台账/文档数字漂移 | `gates.sh` + `docs_gate/check.py`，数字改动同步 `test_counts.json` |

---

## 12. 下一阶段（已规划，未实施）

### 12.1 W10：CLI-first / 去 WebUI（计划已冻结）

完整深度计划：**[`docs/CLI_PLAN.md`](CLI_PLAN.md)**（commit `60d16eb`）。摘要：

- 目标：AI 用 `aether-app <cmd> --json` 完成「建模 → 检查 → 交付 → 回读验证」，不需要截图/坐标/浏览器；
- 架构：CLI 在**进程内**调用 `LiveAppBackend::dispatch_http`（无端口/无网络，与 UI 同语义）；
  子命令留在同一个 exe，`serve` 保留 HTTP；TUI 是独立 feature/crate（默认不编译）；
- 里程碑：W10.1 CLI 骨架 → W10.2 交付链路 → W10.3 AI 工具面（capabilities/mcp-call）→
  W10.4 命令面 parity（76 条静态命令）→ W10.5 script/session → W10.6 TUI（可选）→ W10.7 文档/门禁；
  合计 8–10 轮（不做 TUI 5–6 轮）；
- 验收：C1–C8（双路快照等价、导出 sha256 相等、parity 矩阵、诚实失败、空 PATH 离线、确定性、文档一致）
  + T1–T10（AI 只用 CLI、0 截图）；
- **待用户拍板 4 个决策**（见 `CLI_PLAN.md §11`）：二进制名/是否附 `aether.exe`；双击默认行为；
  JSON 默认 compact/pretty；TUI 时机。

### 12.2 之后的路线（建议波次）

1. **W11 诚实性收尾**：§10.1 的 1–4 项 + 既有 G3/G6 P2。
2. **W12 原生外壳决策**：Tauri/WebView2 迁移评估（真原生菜单/拖拽/系统快捷键）；只换壳，CLI 不受影响。
3. **W13+ 能力路线**：装配 BOM UI 入口、FEA 产品通道、钣金 DSL 接线、Class-A 曲面边界等
   （解禁条件见 `docs/CAPABILITY_SCOPE.md`）。

---

## 13. 关键决策台账（简表）

| 决策 | 内容 | 记录位置 |
| --- | --- | --- |
| D-032 | 产品默认后端 = OCCT；解析内核保留库路径 | `crates/aether-app/Cargo.toml` 注释、`docs/CAPABILITY_SCOPE.md` |
| WP-I5 | 交付 = 单 exe + 内嵌 dist + 本地回环 HTTP + 浏览器 `--app` 窗口（非 Tauri/Electron） | `apps/desktop-shell/README.md` |
| D-050 | 窗口文案采用 macOS 符号语言（⌘ 等），即使运行在 Windows | `docs/evidence/gui_research/02_macos_design_language.md` |
| W9 overlay 层 | 所有浮层必须 portal 到 `#aether-overlay-root`（fixed/z40），禁止 `absolute z-popover` | `apps/workbench-ui/src/components/primitives/overlayLayer.tsx` 头注释 |
| W9 DSL 追加语义 | feature 命令追加 `\|> op(…)` 到最后一条管线；不得生成 `let b = a \|> op()` | `apps/workbench-ui/src/commands/dsl.ts` 注释 + `dsl.test.ts` |
| W10 CLI-first | 结构化 JSON + 稳定退出码 + 单二进制子命令；WebUI 保留为可选视图 | `docs/CLI_PLAN.md` |

**六状态词汇**（UI/CLI/文档必须一致）：`live` / `degraded` / `refused` / `library-only` / `absent` / `unknown`。
规则：`unknown` 永远是灰色、绝不显示为绿；拒绝要带原因；不得发明状态/指标。

---

## 14. 协作流程与纪律（继续照做）

- 每个工作包 = **1 个实现子代理 + 1 个独立无记忆审查子代理**，审查产出 `REVIEW.md`；
  实现者与审查者不共享上下文，审查者只认机器证据。
- Lead 负责：拆 WP、写任务书、派活、合并、跑门禁、写结论；**不代替审查者下"通过"结论**。
- 证据纪律：结论必须有可复跑命令 + 机器判据 + 截图/JSON 落盘在 `docs/evidence/`；禁止"声称"。
- 诚实纪律：不许把未接线包装成成功；失败必须带原因；未验证项写 `unknown` 并说明缺什么。
- 门禁纪律：任何"完成"声明前必须 `gates.sh` + `docs_gate` + （若改 UI）`pipeline.sh` 全绿；
  改数字后同步 `test_counts.json` 与 AUTO 块。
- Git 纪律：一次逻辑变更一个 commit；dist/manifest 与源码同 commit；不提交 `plan_review/*.log` 与 W9 原始截图。

---

## 15. 交接 Checklist（新 Lead 第一小时）

1. `cd /g/newcad && git log --oneline -8 && git status --short` → 确认 HEAD=`60d16eb`、工作树干净。
2. 读本文 §0–§4；再读 `docs/GUI_OVERHAUL_REPORT.md`、`docs/evidence/gui_waves/W9/DEFECT_REPORT.md`。
3. 跑 **UI 单测**：`node "$PNPM" --dir apps/workbench-ui exec vitest run` → 551/551。
4. 跑 **文档门禁**：`python tools/docs_gate/check.py` → PASS。
5. 确认服务：`curl -s -o /dev/null -w '%{http_code}\n' http://127.0.0.1:7878/` → 200；
   否则 `target/release/aether-app.exe --serve 7878 --ui`。
6. 打开 `http://127.0.0.1:7878/?theme=light&sample=plate`，点顶栏「文件 / 更多 / ⌘K」，确认菜单可见可点
   （W9 修复的回归测试；evidence 见 `W9/key_shots/01..04`）。
7. 若改 UI：先跑 `bash tools/ui_gate/pipeline.sh --ui-only` 熟悉流水线；
   改完 UI 必须跑完整 `pipeline.sh`（含 exe 重编 + 离线门）。
8. 若准备做 W10：读 `docs/CLI_PLAN.md`，确认 §11 的 4 个决策，然后从 W10.1 起按 WP 流程开工。
9. 需要复跑三构建门禁时：`bash tools/lead_gate/gates.sh W10`（先 `taskkill //IM aether-app.exe //F`，
   并确保 `CARGO_TARGET_DIR` 未设置、`OCCT_ROOT` 已导出）。
10. 交接完成标准：能独立完成一次「改 UI → pipeline → 门禁 → 证据 → commit」，并能解释 W9 的根因与修复。

---

## 16. 术语表

| 术语 | 含义 |
| --- | --- |
| Phase 16 / 17 | 能力收口阶段（内核/交付）/ GUI 深度重构阶段 |
| W1..W9 | 门禁波次编号（`docs/evidence/waves/W*`）；W8/W9 是 GUI 改造与交互审查 |
| WP-G0..G6 | Phase 17 的 GUI 工作包 |
| A1–A4 | W9 四个分区审查子代理（AppBar / MenuBar / CommandBar / 面板与视口） |
| R1–R5 / F1–F3 | W9 修复项编号（见 §4.4） |
| `hitsSelf` | 浮层面板中心点命中的元素是否在面板内（W9 遮挡判据） |
| `delivered` | CDP 真实点击事件是否送达目标控件 |
| ALL_GATES | 三构建门禁全绿标记（`gates.sh` 产出） |
| 三构建 | 产品默认 OCCT / analytic（`--no-default-features`）/ OCCT crate 套件 |
| 预构建产物 | `apps/workbench-ui/dist/**`（force-tracked，由 manifest 绑定字节，必须用 pipeline 重生成） |
| 六状态词汇 | live / degraded / refused / library-only / absent / unknown（诚实性口径） |
| W10 | CLI-first（去 WebUI）阶段的计划代号；当前只有计划 |

---

## 17. 快速命令卡（可复制）

```bash
# 环境
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
unset CARGO_TARGET_DIR
PNPM="C:/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"
PY="C:/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/python.exe"

# UI
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
node "$PNPM" --dir apps/workbench-ui exec vitest run

# 交付流水线 / 门禁 / 文档门禁
taskkill //IM aether-app.exe //F
bash tools/ui_gate/pipeline.sh
bash tools/lead_gate/gates.sh W10
"$PY" tools/docs_gate/check.py

# 运行产品
target/release/aether-app.exe --serve 7878 --ui

# W9 真实交互回归（需服务在 7878）
bash tools/ui_audit/verify_final.sh
```
