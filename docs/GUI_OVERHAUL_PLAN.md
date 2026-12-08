# AETHER-CAD GUI 深度重构计划（Phase 17）

- 状态：**调研完成，待执行**
- 日期：2026-12-08
- 调研产物：`docs/evidence/gui_research/`（5 份报告 + 1 张"重构前"截图）
- 基线：`master@7a9e579`（tracked 工作树干净）
- 目标判据：见 §7；执行顺序：见 §9

---

## 0. 目标（一句话）

把 `apps/workbench-ui` 的呈现层**整体重写**为「macOS 设计语言（Liquid Glass 语义，按工业密度收紧）+ 工业 CAD 交互范式（Onshape 右侧检查器位 / Fusion 左树+底部时间线 / Shapr3D 命令搜索 / Rhino 命令行）」的桌面级工作台，
**能力诚实映射、离线单文件交付不变、全部门禁绿灯**；数据层与后端契约**零破坏**。

不是"换皮"：现有 8 个组件中 5 个重写、1 个删除、1 个保留、1 个（视口）按引擎级重写；
新增设计系统层、通用控件库、命令/快捷键层、历史层、视口引擎层、MCP 客户端层（约 8k 行新前端代码）。

---

## 1. 调研结论（5 路，报告见 `docs/evidence/gui_research/`）

| # | 报告 | 一句话结论 |
|---|---|---|
| 00 | `00_before_current_ui_2026-12-08.png` | 现状截图（headless Chrome，1734×904）：暗色板 + 一排小按钮 + 大空白，无菜单/工具栏/树/检查器/状态栏/视图立方，首次启动空模型无引导 |
| 01 | `01_current_ui_audit.md`（604 行） | 设计系统为零（`index.css` 3 行、`theme.extend={}` 空）；**视口每 hover 重建 WebGL 上下文**（`Viewport3D.tsx:256-266`）、不响应窗口缩放/不设 DPR；3 处假数据/假交互；14 条 HTTP 只接 7 条；58 个测试构成真实回归网 |
| 02 | `02_macos_design_language.md`（1105 行） | 两层模型（功能层玻璃 / 内容层不透明）、**inspector 必须不透明**、**不造 macOS 红绿灯**（Chromium `--app` 有原生标题栏）、密度控件 24 / 行 22、模糊预算（可见面 ≤3、半径 ≤24px、视口交互期关 blur）；给出可直接粘的 `tailwind.config` + `tokens.css` |
| 03 | `03_industrial_cad_ux_patterns.md`（788 行） | 骨架 = B×C 杂交 + 命令搜索 + 命令行兜底；五命令通道（菜单条/44px 命令区/⌘K 面板/视口命令行/右键菜单）；keymap 与冲突消解；P0 十项 48–58 人天 |
| 04 | `04_ui_build_toolchain.md`（563 行） | **链路可行且离线**：tsc 4.5s → vite 9.4s → 清单 0.3s → exe 6.9s → WP-I5 门禁 1.2–4.4s（热态端到端 ≈22–26s）；**不能新增依赖**（离线 store 不完整）；dist↔exe 有钉，src↔dist 无钉（必须严格走 build 流程） |
| 05 | `05_kernel_capability_matrix.md`（604 行） | HTTP 面窄（14 路由）但 **`POST /api/mcp` 挂 29 个工具**；建模 DSL 30 算子；导出通道按句柄归属分裂（IGES/HLR 仅 analytic 句柄）；装配/BOM/钣金/标准件库/FEA 为 library-only；**H1–H18 十八条诚实性红线** |

### 1.1 必须立刻处理的现有 UI 假象（05 报告 §6.2，节选）

| ID | 元素 | 现状 | 本轮处置 |
|---|---|---|---|
| H1 | 3D Git Diff 面板 | 硬编码 `+4,200 mm³`（`Git3DDiffView.tsx:15`） | **删除假面板**；接真数据前不展示任何体积数字 |
| H2 | Class-A Zebra | 只是 `wireframe` | 改名「线框」；真实曲率/斑马走 MCP 并标注 |
| H3 | 2D Sketch | 只切俯视相机 | 改名「顶视」并标实验性 |
| H4 | Cut Z | 客户端 `clippingPlanes` | 改名「可视裁剪（近似）」 |
| H5/H6 | `.DXF`/`.IGS`/`.SVG` 导出 | 打错通道恒 501 / 仅 analytic 可用 | 按真实响应禁用并显示原因；导出回执显示实测 schema |
| H7 | 4-View VLM | live 恒 "not exposed" | 未接线前禁用 |
| H8 | 时间线增删改 | 只改前端数组不重算 | 改为「写源码 + evaluate」事务，或只读 |
| H10 | 参数滑杆范围 | 合成范围被当成规格边界 | 标「滑杆范围（非规格）」 |
| H11/H12/H13/H14 | 质量/多体/自愈/网格降级 | 契约有字段，UI 未显示 | 状态栏 + 检查器显式呈现 |
| H17 | 锚点 | 只是记录，不驱动重建 | 标「仅记录语义选区」 |

> 其余 H9/H15/H16/H18 见 05 报告；逐条处置在 WP-G6 交付，验收表列入 §7-G8。

### 1.2 现有资产（保留，不重写）

`store/cadStore.ts` 的数据契约与 58 个测试（行为回归网）、`api/backendClient.ts` 协议层、`lib/{format,params,meshSource,semanticSelector}.ts`、`types/contracts.ts`、`providers/*`（**路径与导出签名不得动**：`vite.config.ts` 的别名正则依赖它）。

---

## 2. 硬约束（调研实测，违反即失败）

| # | 约束 | 证据 |
|---|---|---|
| C1 | **离线、零外链**：`dist` 内不得出现 `http(s)://` CDN / Google Fonts / 远程图标；字体只能用系统栈（无 `@font-face`） | `wp_i5_offline_ui.rs` 断言 + 04 §2.4 |
| C2 | **不新增 npm 依赖**：离线 pnpm store 不完整（缺 lucide/esbuild optional 包），`node_modules` 是唯一工具链；Tailwind 停留 3.4 | 04 §R1/R4 |
| C3 | **dist 入库 + sha256 双钉**：`build.rs` 编译期校验 `prebuilt.integrity.sha256`；改 dist 必须重生成清单再重编 | 04 §3 |
| C4 | **src↔dist 无自动校验**：只重建 exe 会"全绿但发旧 UI"；每阶段必须显式走 build→清单→cargo | 04 §R2 |
| C5 | **`index.html` 必须含** `AETHER-CAD Industrial Workbench`、`id="root"`、无外链 | `wp_i5_offline_ui.rs:306-332` |
| C6 | **端口 7878 烘焙**：UI 的 API base 在构建期写死 | `apps/workbench-ui/README.md` |
| C7 | **Chromium `--app` 无原生菜单栏**：`⌘W/⌘N/⌘T/⌘Q/⌘M` 收不到 keydown，禁止绑定 | 03 §2.3 |
| C8 | **单入口单 chunk**：`build.rs` 只嵌 `dist/**`，无 SPA 回退 → **不做 URL 路由**，面板/tab 走内存态 | 01 §R-4 |
| C9 | **`prebuilt.integrity.sh --write` 不可作权威**（丢注释头、产出 `*` 格式；sha256sum 缺失时静默截断） | 04 §3.4 |
| C10 | **不做 Tauri/Electron 壳**：本轮不引入原生窗口（红绿灯、`-webkit-app-region` 在 `--app` 下不成立） | 02 §4.1 |
| C11 | **零 Rust 改动**：本轮不新增 HTTP 路由，能力走现有 REST 14 条 + `POST /api/mcp`（29 工具） | 05 §2、§5 |
| C12 | **诚实性口径**：能力状态词表 live/degraded/refused/library-only/absent；UI 不得把 refused 说成错误、不得把 unknown 显示为绿 | 05 §0.1、§6.1 |

---

## 3. 设计决策（冻结）

- **D-048（范围）**：Phase 17 = **纯前端重写 + 打包验收**；后端零改动。理由：UI 所需能力可经 `/api/mcp` 覆盖；Rust 改动会牵动测试名台账与三构建门禁，本轮收益/风险比低。
- **D-049（数据层）**：`cadStore` 契约不动；新增独立 `uiStore`（布局/主题/工具/命令面板/通知）+ `history`（文本事务）+ `viewportStore`（相机/显示样式/剖切）。**不拆 cadStore、不改 provider 路径**。
- **D-050（视觉）**：采用 macOS 26 Liquid Glass **语义**但按 CAD 收紧——inspector 不透明；可见模糊面 ≤3、半径 ≤24px、视口拖拽期 `data-interacting` 关 blur；**不造红绿灯**；密度：控件 24 / 表格行 22 / 菜单 24 / 正文 13px。
- **D-051（语言）**：i18n，**zh-CN 默认 + en 回退**；诚实标记（`MOCK DATA`、`degraded`、`refused`）双语保留。
- **D-052（依赖）**：零新增依赖；图标仅 `lucide-react`（已装，`absoluteStrokeWidth`）。
- **D-053（打包）**：dist 重建权威流程 = `vite build` → **python 清单脚本**（04 §3.2）→ `cargo build --release` → `wp_i5_offline_ui`；`prebuilt-integrity.sh --write` 仅作参考。
- **D-054（判据）**：每阶段门禁 = `tsc --noEmit` + `vitest run` + 三尺寸 headless 截图 + dist/清单/exe + WP-I5 测试；最终再加全量回归与文档。

---

## 4. 信息架构（采用 03 报告 §1–§2）

```
┌──────────────────────────────────────────────────────────────────────────────┐ 26 AppBar
│ ◆ AETHER-CAD  gbx45_housing.aether • │ ● LIVE 127.0.0.1:7878 · 38ms │ ⌘K  ⓘ  ⋯ │
├──────────────────────────────────────────────────────────────────────────────┤ 26 菜单条（自绘）
│ 文件 编辑 视图 建模 检查 交付 帮助                        ⌕ 搜索命令            │
├──────────────────────────────────────────────────────────────────────────────┤ 44 命令区
│ [建模][装配][检查][交付]  ⟂布尔 ⌾打孔 ⬚抽壳 ◜圆角 ◺倒角 ⣿阵列 ⇋镜像 ⎓曲面 …  │
├──────────────────────────┬──────────────────────────────────┬────────────────┤
│ 设计历史        ⌕ 过滤 ⟳ │                                  │ 属性检查器  ⌄  │
│ ▲ 基准/原点              │      ┌ Front ▾ ┐   ╭────────╮      │ 面 F12 / 参数   │
│ ① box      L12 +128k     │      │           │   │  TOP ▲ │      │ 面积 412.7mm²   │
│ ② hole     L18 −3.2k     │      │  (3D)     │   │ ◀ ● ▶  │      │ 来源 Fillet.3   │
│ ③ shell    L21 ⚠降级     │      │           │   ╰ FRONT╯      │ 质量/惯量/密度   │
│ ━━━ 回滚 ━━━━━━━━━━━     │      └ L24 ┘      ╱ triad        │ 材料/公差        │
│ ④ fillet   L24 ✕拒绝     │   ⌖测量 ◱剖切 ▦样式 ⛶适配 ◉过滤   │                │
├──────────────────────────┴──────────────────────────────────┴────────────────┤
│ 时间线 ①box ②hole ③shell ④fillet ◀ ▶ ▶︎ 1× [====●────] 24/24 导出当前步      │ 88 抽屉
├──────────────────────────────────────────────────────────────────────────────┤ 24 状态栏
│ ● LIVE 38ms │ 24/24 步 │ mm │ X 12.40 Y −3.10 Z 48.02 │ 2面 1边 · Fillet.3 │ 水密 ✓ │ ⚠1 │
└──────────────────────────────────────────────────────────────────────────────┘
```

- 面板尺寸/折叠规则/记忆：按 03 §1.4（左 280 `clamp(220,22vw,340)`、右 320 `clamp(260,24vw,380)`、时间线 88/展开 200、命令区 44、状态栏 24；视口最小 480×320）。
- 五命令通道：菜单条（低频/危险）、命令区（高频 12–16）、`⌘K` 命令面板（**全部命令**，含禁用原因）、视口左下命令行（模式命令 + **直接写 DSL 片段** 插到光标处）、右键上下文菜单（面/边/特征/空白）。
- keymap 按 03 §2.3（`F` 适配、`1..7` 标准视图、`X` 剖切、`W` 显示样式、`B/H/⇧S/R/C/P/M/N/⇧G/⇧T/A/I/D/E/⇧M/⌫`）；冲突消解理由写进实现注释。
- 状态色**三重编码**（颜色+形状+文本）；四态徽标：`live / degraded / refused / unknown`。

---

## 5. 工作包（WP-G0 … WP-G6，实施由独立子代理完成，配套独立审查）

> 写域为**白名单**：只允许改自己名下的文件；跨域接口以 `src/design/contracts.ts`（G0 产出）与 `src/layout/panelApi.ts`（G1 产出）为准。
> 每个 WP 交付：`docs/evidence/gui_waves/<WP>/REPORT.md` + 证据日志 + 新增测试；审查者写 `REVIEW.md`（无记忆独立复核）。

| WP | 名称 | 范围（新建/重写） | 写域 | 依赖 | 规模 |
|---|---|---|---|---|---|
| **G0** | 设计系统基础层 | `styles/{tokens,base,tailwind}.css`、`design/{tokens.ts,contracts.ts,theme.tsx}`、`components/primitives/**`（Button/IconButton/ToggleButton/Menu/MenuItem/Panel/SplitPane/Field/NumberInput/SliderField/Select/Checkbox/Tooltip/Popover/Dialog/ConfirmDialog/Tabs/Badge/StatusPill/Kbd/Toast/Skeleton/EmptyState/ErrorState/Spinner/Table/VirtualList）、`i18n/{index,zh-CN,en,glossary}.ts`、`main.tsx`、`index.css`、`tailwind.config.js`、`index.html`（仅 title/lang，保留 C5 字样） | `apps/workbench-ui/src/{styles,design,components/primitives,i18n}/**`、`src/main.tsx`、`src/index.css`、`tailwind.config.js`、`index.html` | — | ≈2.4k 行 |
| **G1** | 应用外壳 | `layout/{AppShell,AppBar,MenuBar,CommandBar,StatusBar,PanelHost,SplitPaneShell}.tsx`、`uiStore`（布局/折叠/主题/记忆）、面板注册 `panelApi.ts`、`App.tsx` 重写为纯编排 | `src/layout/**`、`src/store/uiStore.ts`、`src/App.tsx`、`src/App.test.tsx` | G0 | ≈1.3k 行 |
| **G2** | 命令 / 快捷键 / 菜单 | `commands/{registry,types,catalog,palette}.tsx`（⌘K）、`shortcuts/{registry,useShortcuts,helpDialog}`、`features/line-editor/`（视口左下命令行，DSL 直写） | `src/commands/**`、`src/shortcuts/**`、`src/features/line-editor/**` | G0,G1 | ≈1.0k 行 |
| **G3** | 视口引擎重写 | `features/viewport/{Viewport3D,ViewportOverlay,ViewCube}.tsx`、`engine/{SceneManager,CameraController,Picker,Materials,Clipping,Overlays,ToolRegistry}.ts`、`store/viewportStore.ts`、测量（网格拾取 + 标注，标注"网格精度"） | `src/features/viewport/**`、`src/store/viewportStore.ts` | G0 | ≈2.0k 行 |
| **G4** | 特征树 / 编辑器 / 时间线 | `features/{tree,editor,timeline}/**`：steps 树（回滚/抑制/重命名/失败标红）、代码编辑器（行号/高亮/诊断/span↔3D 联动）、时间线抽屉（rAF、键盘步进、导出当前步） | `src/features/{tree,editor,timeline}/**` | G0,G1 | ≈1.7k 行 |
| **G5** | 检查器 / 参数 / 质量属性 | `features/{inspector,params}/**`：选择→面/边/特征元数据；参数网格（NumberInput+单位+范围+拖拽+搜索+`mutability_kind` 三态）；质量/惯量/密度（含 `density_source`、`inertia=null` 原因） | `src/features/{inspector,params}/**` | G0,G1 | ≈1.4k 行 |
| **G6** | 交付 / 诊断 / 能力面 | `api/{mcpClient,endpoints,errors}.ts`（**`/api/mcp` 29 工具**客户端）、`features/{delivery,diagnostics,capabilities}/**`：导入向导、导出面板（真实探测 + 回执 schema）、图纸预览（SVG）、错误中心、能力清单（`tools/list` 实时）、诚实性徽标接线 | `src/api/**`（扩展）、`src/features/{delivery,diagnostics,capabilities}/**`、`src/lib/format.ts`（修剪接入） | G0,G1 | ≈1.6k 行 |
| **G7** | 集成 / 打包 / 文档 / 验收 | Lead：全量回归、dist+清单+exe、三尺寸×两主题截图、`docs/GUI_DESIGN_SYSTEM.md`、`docs/GUI_OVERHAUL_REPORT.md`、`docs/evidence/gui_waves/W8/` 门禁日志 | `docs/**`、`apps/workbench-ui/**`（集成收口） | G0–G6 | — |

### 5.1 关键实现约定

1. **视口必须只有一个 WebGL 上下文**：`SceneManager` 单例 + 单 rAF + `ResizeObserver` + `setPixelRatio(min(dpr,2))`；hover/选择只更新材质与 overlay，**禁止在依赖 hover 的 effect 里 new Renderer**。
2. **拾取与高亮**：`Picker` 负责 raycast、pre-highlight、面/边过滤、框选；选择集写入 `viewportStore`，检查器订阅。
3. **参数/命令统一走文本事务**：任何"命令"的产物 = 一段 DSL 文本 diff（插入/替换），经 `applyTextEdit` → 重新 evaluate；滑杆拖动合并为一笔历史。
4. **历史层**：`history.ts` 对 `sourceCode` 做快照/逆操作，`⌘Z/⇧⌘Z`；后端无状态。
5. **诚实展示**：每个徽标/按钮的 disabled 原因必须来自数据（响应字段 / `tools/list` schema / 快照 `degraded`），禁止硬编码假成功。
6. **性能红线**：evaluate 加 debounce + `AbortSignal` + 请求序号（丢弃过期响应）；拖拽期 ≤16ms/帧；模糊面预算见 D-050。

---

## 6. 现有 58 测试的处置

- **保留不动**：`mock gating` / `format` / `params` / `store 状态机` / `live backend` / `anchors` / `网格 IPC` / `网格流式` / `HTTP 面`（01 §4.3）。
- **有意识改写**（仅 UI 文案/DOM 断言，语义不降级）：`AutoParamPanel`（→ NumberInput，断言 `param-control-<name>` + 数值格式）、`MockDataBadge`（testid 保留）、`App.test.tsx`（改为断言 `data-testid="app-shell"/"statusbar"` + `data-status`，不再断言英文文案）、`VITE` 相关不动。
- **新增测试目标 ≥45 条**：primitives（≥10）、commands/palette（≥8）、shortcuts（≥6）、history（≥6）、viewport engine 纯函数（≥10：相机矩阵/拾取命中/显示样式状态机）、导出面板（≥4）。
- **禁止靠删测试变绿**：任何测试改动必须在 WP REPORT 中逐条列出"旧断言→新断言→理由"。

---

## 7. 验收判据（G-1 … G-10，全部可机器复跑）

| # | 判据 | 验证方式 |
|---|---|---|
| G-1 | 类型/单测：`tsc --noEmit` 0 错；`vitest run` 全绿，用例数 ≥103（58 保留/改写 + ≥45 新增） | 命令 + 日志 |
| G-2 | 离线构建：`vite build` 产物无 `http(s)://` 外链、无 `@font-face`、无远程图标 | grep 断言（脚本） |
| G-3 | 交付链：dist 重建 → 清单重生成 → `cargo build --release` → `cargo test -p aether-app --test wp_i5_offline_ui` 8/8 绿 | 命令日志 |
| G-4 | 视觉：1440×900 / 1280×800 / 1024×700 × 深/浅两主题 = 6 张 headless 截图；无横向溢出、无面板重叠、视口 ≥480×320 | 截图 + DOM 断言 |
| G-5 | 交互 P0：菜单条/命令区/⌘K 面板/命令区禁用原因/状态栏/视图立方+标准视图/显示样式四档/剖切/测量/特征树回滚/参数编辑/导出面板/错误中心/快捷键帮助 —— **逐项可点且行为与说明一致** | 手工走查清单 + 自动 DOM 断言 |
| G-6 | 视口健康：单一 WebGL 上下文（hover 不重建）、窗口缩放正确、DPR 生效、拖拽 ≥30fps（按帧时间采样）、无内存泄漏（dispose 计数） | 引擎单测 + 运行时探针 |
| G-7 | 诚实性：05 报告 H1–H18 逐条处置有证据（删除/改名/禁用原因/真实数据源），无新增假按钮 | 对照表 + 截图 |
| G-8 | 可访问性：图标按钮 100% `aria-label`、可聚焦控件 `focus-visible`、正文对比度 ≥4.5:1、`prefers-reduced-motion` 生效 | axe-lite 脚本（自写断言）+ 抽查 |
| G-9 | 三构建与文档门禁不回归：`tools/lead_gate/gates.sh` 仍 `ALL_GATES=1`；`docs/evidence/docs_gate/check.py` 通过 | 命令日志 |
| G-10 | 交付物：`docs/GUI_DESIGN_SYSTEM.md`、`docs/GUI_OVERHAUL_REPORT.md`、6 张截图、每 WP 的 REPORT+REVIEW、可双击 exe | 文件存在 + 截图目检 |

---

## 8. 门禁与构建链（实测配方，04 报告 §4）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"
CARGO=/c/Users/zsfzr/.cargo/bin/cargo.exe
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'

# U1 类型 + 单测（≈4.5s + ≈3s）
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
node "$PNPM" --dir apps/workbench-ui exec vitest run

# U2 重建 dist（≈9.4s）
node "$PNPM" --dir apps/workbench-ui exec vite build

# U3 重生成完整性清单（≈0.2s；python 脚本见 04 §3.2）
python /tmp/regen_manifest.py apps/workbench-ui --check   # 期望 OK

# U4 重建 exe（≈6.9s）
"$CARGO" build -p aether-app --release

# U5 打包离线门禁（≈1.2–4.4s，8/8）
"$CARGO" test --release -p aether-app --test wp_i5_offline_ui

# U6 截图验收（三尺寸×两主题）
chrome --headless=new --disable-gpu --window-size=1440,900 --screenshot=<out>.png http://127.0.0.1:7878/
```

**陷阱**：`vite build --outDir` 绝对路径必须是 Windows 形式；`pnpm` 全局参数 `--dir` 在 `exec` 之前；`git add -f apps/workbench-ui/dist`（dist 被忽略）；OCCT_ROOT 未导出会导致 NURBS 桥静默缺失。

---

## 9. 执行顺序（波次）

| 波 | 内容 | 并行度 |
|---|---|---|
| W1 | G0 设计系统基础层（先冻结 `design/contracts.ts`） | 1 |
| W2 | G1 外壳 + G3 视口引擎（写域不相交） | 2 |
| W3 | G2 命令层 + G4 树/编辑器/时间线 + G5 检查器/参数 + G6 交付/诊断/MCP | 4 |
| W4 | 集成（Lead）：冲突收口、测试合并、全量门禁、打包 | 1 |
| W5 | 截图验收 + G7 文档 + 独立审查 | 2 |

每个 WP 完成后：实现者写 REPORT → 独立审查者写 REVIEW（可信/有条件可信/打回）→ Lead 合并并跑门禁。

---

## 10. 风险与回滚

| # | 风险 | 缓解 |
|---|---|---|
| R1 | 视口重写引入回归（当前 58 测试把 Viewport3D mock 掉，无覆盖） | G3 自带引擎单测 + hover/缩放探针；保留旧视口文件到 W4 再删（git 历史可回滚） |
| R2 | dist 重建失败/清单漂移导致 Rust 门禁红 | 每 WP 结束即跑 U1–U5；清单脚本 `--check` 进 CI 步骤 |
| R3 | 并行 WP 触碰同一文件（App.tsx / workbench.test.ts / index.html） | 白名单 + 接口冻结（G0 产出 contracts，G1 产出 panelApi）；测试文件按 describe 块归属 |
| R4 | 模糊材质拖垮 3D 性能 | D-050 预算 + `data-interacting` 关 blur + 引擎单测 |
| R5 | 中文 i18n 改动触发旧测试红 | §6 逐条登记改写，禁止静默删断言 |
| R6 | 工作量超预期 | 波次化，W3 四路可裁剪（G6 可降级为"禁用+说明"） |

---

## 11. 不做清单（明确边界）

- 不做 macOS 红绿灯/窗口拖拽/全局快捷键（Chromium `--app` 无此能力）
- 不做 URL 路由/多文档/多窗口/云协作
- 不做 Tauri/Electron 原生壳（另立 WP）
- 不新增 npm 依赖、不升 Tailwind 4、不引入 UI 框架（Radix/shadcn 等）
- 不写任何 FEA 入口（D-044）；装配/BOM/钣金/标准件仅在有真实通道后出现，否则不出现
- 不伪造进度条/假体积/假受控状态（H1–H18 全部处置）

---

## 12. 交付物

1. 代码：`apps/workbench-ui` 重写（≈8k 行）+ 重建 `dist` + 清单 + release exe
2. 设计规范：`docs/GUI_DESIGN_SYSTEM.md`（tokens/组件/材质/动效/无障碍）
3. 重构报告：`docs/GUI_OVERHAUL_REPORT.md`（前后对比截图、逐 WP 结果、诚实性处置表、门禁日志）
4. 证据：`docs/evidence/gui_waves/`（每 WP REPORT/REVIEW/logs）+ `docs/evidence/gui_research/`（本研究）
5. 可双击 exe 与桌面快捷方式（沿用 Phase 16 的 `apps/desktop-shell/`）
