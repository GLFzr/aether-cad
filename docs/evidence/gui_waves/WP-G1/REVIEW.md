# WP-G1 · 应用外壳 — 独立审查报告（REVIEW）

- 审查对象：`WP-G1`（Phase 17 · W2）交付：`apps/workbench-ui/src/layout/**`（19 文件）、`src/store/uiStore.ts`、`src/App.tsx`（212→56 行）、`src/App.test.tsx`
- 审查方式：**无记忆复核** —— 不采信作者日志结论，全部命令与页面测量由审查者本机重跑；作者 `REPORT.md` 仅作线索
- 审查基准：`docs/GUI_OVERHAUL_PLAN.md` §3 D-050 / §4 / §7（G-1/G-4/G-5/G-8）；`docs/evidence/gui_research/03_industrial_cad_ux_patterns.md` §1.3/§1.4/§2.1/§6；`02_macos_design_language.md` §4.2/§4.6/§4.7；G0 冻结契约 `src/design/contracts.ts`、`src/components/primitives/index.ts`
- 审查日期：2026-12-08（23:38–00:05）
- 审查者：rev-g1（未修改任何代码、未 commit；仅新增本文件）

---

## ① 判定

> **有条件可信（Conditionally trustworthy）** —— 不以“打回”处理，但**不签发无条件可信**。

理由（三段式）：

1. **G1 自身写域内，事实与判据基本成立**：`tsc` 全仓 0 错且 G1 作用域无错误；G1 的 4 个测试文件 **38/38 绿**（23+7+4+4，与报告一致）；生产构建成功；真实 Chromium 下 1440/1280/1024 × zh/en 六种组合**无横向溢出、命令区无裁切、视口 ≥480×320、dock 宽度与 §1.4 的 `clamp` 完全吻合**；`dist`/清单/依赖/`index.html` 零改动；G1 源 0 硬编码色、0 外链；写域内只有 `App.tsx`/`App.test.tsx` 两个 tracked 文件被改。
2. **但存在 3 项 P1**，其中 2 项触及产品红线（mock 数据被渲染成绿色成功态；内部波次/Phase 编号进入用户可见 UI），1 项是**集成缝**（G2 无 `CommandBus` 实现、外壳无挂载点、命令 id 大范围漂移）——不修则 W4 之后菜单条/命令区仍是全禁用，且与报告 §10.1“G2 只需在 main.tsx 传总线”的判断不符。
3. **另有多项 P2**（面板契约与 5 个 chrome 字段被忽略、状态栏 S4/S5 无注入 seam、a11y 三处偏差、density 只接了 1/3、报告 4 处数字/归因不准），均不阻塞验证但必须登记。无 P0。

签收条件（全部满足后可改判“可信”）：
- W4 补齐 G2 集成（bus 适配器 + id remap 表 + `CommandLayer`/`LineEditor` 挂载点），或由 Lead 明确重排该 seam；
- 修掉 mock 态水密绿（`useStatusDigest` 对 mockMode 降为 unknown/加模拟标注）；
- 产品可见文案清掉 `Phase 17 / WP-G1 / G4 / G5` 等内部编号（含 About 弹层、三处空态、时间线“G4”徽标）；
- P2 至少登记进 W4 收口清单（面板契约、状态栏 seam、a11y 三条）。

---

## ② 实测摘要（审查者本机重跑）

命令与环境（未使用作者日志）：

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
node "$PNPM" --dir apps/workbench-ui exec vitest run src/layout src/App.test.tsx
node "$PNPM" --dir apps/workbench-ui exec vitest run
node "$PNPM" --dir apps/workbench-ui exec vite build --outDir C:/Users/zsfzr/AppData/Local/Temp/g1_review_build --emptyOutDir
```

| 项 | 审查者实测（时刻） | 判读 |
|---|---|---|
| `tsc --noEmit`（全仓，23:39 快照） | **2 error，均在 `src/commands/**`（WP-G2，`CommandLayer.tsx:50` TS2349、`icons.ts:22` TS2305）；`src/layout/**`、`src/store/uiStore.ts`、`src/App.tsx` **0 error** | G1 作用域干净；红是 G2 的 |
| `tsc --noEmit`（全仓，23:58 复测） | **exit 0，0 error**（并行 WP 已自修） | 全树已转绿 |
| `vitest run src/layout src/App.test.tsx` | **4 files / 38 tests / 38 passed（3.30s）**：`AppShell.test.tsx` 23、`panelApi.test.ts` 7、`panelMemory.test.ts` 4、`App.test.tsx` 4 | 与报告 38 条一致 |
| `vitest run`（全树，23:39 快照） | 49 files / 398 tests，**1 failed**：`src/features/timeline/probe.test.ts`（WP-G4，rAF 计数 4≠5）；G1 的 4 个文件全绿 | 红是 G4 的 |
| `vitest run`（全树，23:58 复测） | **63 files / 518 tests / 518 passed** | 并行 WP 已修，全树绿 |
| `vite build`（仓库外临时目录） | **成功 3.13s**：`index.html 0.46 kB` / `CSS 50.24 kB` / `JS 826.56 kB (gzip 226.37)` | JS 与报告 826.56 完全一致；CSS 48.93→50.24 为 G1 交付后并行 WP 改 `styles/**` 所致（与 G1 无关） |
| 构建产物离线不变量 | 外链 URL = 0（仅 `127.0.0.1`、w3.org 命名空间、`react.dev/errors` 惰性字符串）；`@font-face` = 0；`AETHER-CAD Industrial Workbench` 与 `id="root"` 均在 | G-2 对当前树成立 |
| 真实 Chromium（临时探针，见下） | inner 1440 / 1280 / 1024 × zh/en：`documentElement.scrollWidth == innerWidth`（无横向溢出）；命令区 14 按钮 `rect.right ≤ strip.right`（**0 裁切**）；状态栏/AppBar/MenuBar `scrollWidth == clientWidth`；视口 **840×573 / 693×413 / 539×413**（≥480×320）；dock **280+320 / 280+307 / 225+260** | §1.4 尺寸与 G-4 在验收宽度上成立 |
| jsdom 宽度断言（临时探针） | 1440→280/320；1280→280/307；1024→225/260（iconOnly=true）；**960→220/260**（视口恰 480）；**959→双 dock 折叠为 28px rail**（iconOnly=true） | `autoCollapseBelowWidth=960` 与 480 最小视口在算术上自洽 |
| 写域/纪律 | `git status`：tracked 改动中仅 `App.tsx`、`App.test.tsx` 属 G1；`dist/`、`prebuilt.integrity`、`package.json`、`pnpm-lock`、`index.html` 全部 clean；`src/layout` + `uiStore` + `App.tsx` 内硬编码 hex/rgb = 0、外链 = 0（唯一 `http://127.0.0.1:7878` 在测试 fixture 内） | 白名单/零依赖/零外链成立 |
| 规模核对 | layout 19 文件 = 3333 行 + `uiStore` 155 + `App` 56 = **3544 行**（报告 3544 ✓）；测试 442+119+111+152 = **824 行 / 38 条**（报告 ✓）；`shellStrings.ts` = **82 键**（报告 ✓）；`App.tsx` 旧 212 → 新 56（`git show HEAD:...App.tsx \| wc -l` = 212 ✓） | 报告规模数字全部准确 |

> **临时浏览器探针说明**：为验证“1280/1024 是否溢出/换行”，审查者在仓库外（`%TEMP%`）复制构建产物 + 注入只读测量脚本，用 headless Chrome 按 6 种 innerWidth×locale 组合测 `scrollWidth/rect`；探针目录已删除，仓库未被改动（`git status` 无新增文件）。这是本次审查唯一超出“纯静态阅读”的手段，数据见上表与 §③-1。

---

## ③ 八维度结论 + 证据

### 1. 骨架与尺寸 —— **通过**

- 高度单源 `SHELL_METRICS`：AppBar 26 / MenuBar 26 / CommandBar 44（折叠 26）/ StatusBar 24 / Timeline 88（展开 200、轨道 22）/ rail 28（`layout/shellMetrics.ts:41-81`）。内联 `style={{height:26}}` 就位于 `AppBar.tsx:217`、`MenuBar.tsx:235`、`CommandBar.tsx:95`、`StatusBar.tsx:64`、`TimelineDrawer.tsx:85`，测试逐条断言（`AppShell.test.tsx:66-92`）。
- dock：左 280 `clamp(220,22vw,340)`、右 320 `clamp(260,24vw,380)`（`shellMetrics.ts:61-73`、`clampDockWidth:116-127`），实测 1440/1280/1024 三档与公式逐像素吻合（280/320、280/307、225/260）。
- 视口：`min-w-[480px] min-h-[320px]`（`AppShell.tsx:116`）；真实浏览器三档实测 840×573 / 693×413 / 539×413。
- 响应式：<960 双 dock 自动折叠（`shellMetrics.ts:130-132`，实测 959→28px rail）、<1280 且双开→命令区图标模式（`shellMetrics.ts:138-143`，实测 1024→`data-icon-only=true`，按钮不换行、不裁切）。
- 与 §1.4 的**已声明偏差**均成立且不影响最小视口：折叠 dock 用 28px rail（§1.4 为 0px）、折叠命令区 26px 图标行（§1.4 为 0px）、时间线折叠 22px 轨道；理由（键盘可达/展开入口）写在 `PanelHost.tsx:13-16`、`TimelineDrawer.tsx:5-12` 与 REPORT §2。
- 1280/1024 溢出实测：`horizontalOverflow=false`；命令区在 `overflow-hidden` 容器内**未被裁切**（`stripClipped=[]`）；英文（en）在 1280 同样不裁切（strip 内容宽 1030 < 可用 1030，14 按钮全可见）。
- 小瑕疵（不构成不通过）：命令区折叠态 26px 内放 28px 按钮（`CommandBar.tsx:95,135`，2px 溢出）+ 时间线 22px 轨道内放 22px `IconButton` 且带 1px 上边框（`TimelineDrawer.tsx:85-95`），高 DPI 下约 1–2px 视觉越界 → P3。

### 2. 面板 API —— **有条件通过**

通过项：
- 注册/注销/排序/稳定快照：`order` 升序→`id`（`panelApi.ts:102-105`）；`refreshSnapshot` 仅在变更时生成新冻结数组（`:107-111,186-189`），可直接喂 `useSyncExternalStore`（`:205-211`）。
- **陈旧 unregister 确实 no-op**：owner token 守卫（`panelApi.ts:160,168,176`），测试覆盖（`panelApi.test.ts:64-78`）；unregister 幂等。
- 0/1/多面板：空态 `EmptyState`（`PanelHost.tsx:86-96`）/单面板裸渲染、dock 独占唯一标题行（`:98-110`，符合 03 §1.5）/多面板 `Tabs`+`TabPanel`（`:112-144`，非激活面板 `hidden` 挂载）。
- 非法注册抛错（`panelApi.ts:151-157`，测试 `panelApi.test.ts:97-102`）。
- **G4/G5 接入只需 `registerPanel`（不需改外壳）已被实际验证**：G4 已产出 `FeatureTreeSlotPanel.tsx`、`TimelineSlotPanel.tsx` 两个“槽就绪包装器”，其注释直接引用本 API；面板注册后外壳实时更新（`AppShell.test.tsx:143-188`）。

不通过/存疑项（P2，见 §④）：
- **与 G0 `PanelSlot` 契约不一致**：`RegisteredPanel extends Omit<PanelSlot,"titleKey">`（`panelApi.ts:74-81`）把 `titleKey` 降为可选、并新增必填 `title`；`contracts.ts:144-159` 仍是必填 `titleKey`。即 `RegisteredPanel` **不能**赋值给 `PanelSlot`（TS 2741），与报告“PanelSlot minus required titleKey / 与契约一致”的表述不符（当前无消费方，故不炸）。
- **5 个冻结 chrome 字段被接收但外壳从不消费**：`defaultSizePx/minSizePx/maxSizePx/collapsible/defaultCollapsed/persistKey` 仅在 `panelApi.ts:61-66,135-140` 出现，`PanelHost.tsx` 全部忽略（`side` 尺寸只来自 `SHELL_METRICS` + 用户拖拽；面板无法设定尺寸/默认折叠/持久键）。G4/G5 若按契约传这些字段会“静默无效”。
- dock 标题固定为 `inspect.tree`/`inspect.inspector`（`PanelHost.tsx:159-163`），面板无法改 dock 标题/动作区；左 dock 的“过滤/刷新”永久禁用（`:241-256`），没有 API 让 G4 启用（G4 只能在自己的面板体内再造工具栏）。

### 3. 状态栏诚实性 —— **有条件通过**

8 个分区逐项核对（`useStatusDigest.ts`，数据全部来自 `cadStore` 只读）：

| 区 | 来源（file:line） | 无数据时 | 判读 |
|---|---|---|---|
| S1 后端 | `backendStatus/mockMode/backendUrl/lastError`（`useStatusDigest.ts:111-178`） | offline/syncing/mock→`unknown`；error→`degraded` | **基本诚实**；延迟恒 `延迟 —`（`:117,243-251`），不编造 `38ms` ✓；mock 显式 `unknown` 灰（测试 `AppShell.test.tsx:122-131`）✓ |
| S2 步数 | `steps.length`+`activeStepIndex`（`:186-193`） | `步数 —` | ✓（`data-steps-known=false`） |
| S3 单位 | 恒 `mm`（`:228`） | — | ✓（无单位设置，报告 §4 已声明） |
| S4 坐标 | **无来源**，硬编码 `X — Y — Z —`（`:229-230`） | 恒 — | ✓ 不编造；但**没有注入 seam**（见 §④ P2） |
| S5 选择 | `selectedFaceIds.length`（`:195-196`） | 面为真实 0；边 `—`（`edgesCount:null`） | ✓ 未把未知写成 0 |
| S6 水密 | 活动步 `is_watertight`（`:198-205`） | `未知`（灰） | **mock 态问题**：mock 数据同样渲染绿色“水密” |
| S7 警告 | `steps[].healing_warning` 计数（`:207-209`） | `警告 —` | ✓（0 为真实计数） |
| S8 消息 | lastError→meshLoadError→anchorsSyncError→vlmReportMessage→mock 加载（`:213-219`） | `—` | 基本 ✓；`meshLoadError/anchorsSyncError` 显示为 `info` 非 error（`:220`）→ P3 |

关键问题（P1，与 C12 红线相关）：
- **mock 态把伪造几何渲染成绿色成功态**：`deriveStatusDigest` 从 `steps` 直接取 `is_watertight`（`useStatusDigest.ts:198-205`），未看 `input.mockMode`；mock 场景的 `is_watertight=true` 因此渲染为 `text-status-green` + “水密”。审查者用临时探针实测：`data-state="true"`、`class="... text-status-green"`、文本“水密”；`AppShell.test.tsx:114-120` 还把这一行为固化成断言。C12 要求“unknown 不得显示为绿”，且 05 报告口径为“mock 为伪造数据” —— 当前 S6（以及 S2/S7 的数字）来自 mock 时没有任何 provenance 标记，仅靠 AppBar 的 MOCK DATA 徽标兜底。**建议**：mockMode 时 S6 强制 `unknown`（或在文本后加“（模拟）”、灰化），S2/S7 加 `data-mock=true` 或后缀。
- **health 失败映射**：`case "error"` → `degraded`（`useStatusDigest.ts:150-158`），“degraded”在契约里语义是“带 fallback 的降级可用”，而连接失败其实无 fallback；但 `refused` 是能力判决、`unknown` 会丢失“连接失败”信息，四态内取 `degraded` 是**可接受的折衷**，报告 §4 已声明。保留为 P2 建议：错误详情已在 `detail`/S8 展示，可考虑改用 `unknown` + 错误文案，或在 `StatusPill` 语义表里为“传输失败”单列理由。

### 4. 布局记忆 —— **有条件通过**

- key/版本：单一 `aether.ui.layout`、`LAYOUT_MEMORY_VERSION=1`（`layoutConstants.ts:9`、`panelMemory.ts:29`）；持久字段 = `version + stage/density/leftWidth/rightWidth/bottomHeight/leftCollapsed/rightCollapsed/bottomCollapsed/commandBarCollapsed`（`:36-62`，共 **10 个 key**，报告写“13 字段”不实）。
- 恢复/持久化：首帧在 `useState` 初始化器里同步 hydrate（无布局闪烁，`useLayoutMemory.ts:38-41`），变更去重后写回（`:43-55`）；`data-density` 挂 `<html>`（`:59-70`）。
- StrictMode 双挂载：**通过**（`AppShell.test.tsx:369-402`，实测记忆不被清空；hydrate 幂等）。
- 异常输入：坏 JSON/`null`/数组/逐字段类型错误/超界宽度全部兜底并 clamp（`panelMemory.ts:107-141`，测试 `panelMemory.test.ts:63-90`）；storage 不可用/抛异常不炸（`:71-78,147-175`）。
- 存疑（P2/P3）：① 解析时**忽略** `parsed.version`（`:118-119` 直接写当前版本），未来不兼容结构会静默按 v1 字段解析；② hydration 在 render 阶段写 zustand（`useLayoutMemory.ts:38-41`）——当前只因为 `AppShell` 是 uiStore 的唯一早期订阅者才无告警，属脆弱写法；③ 窗口 <960 时“手动展开”覆盖自动折叠（`AppShell.tsx:81-87`）会把双 dock 强制打开，此时 960 以下只剩 <480 视口且父级 `overflow-hidden`（`AppShell.tsx:104`）→ 直接裁切视觉、无法滚动（仅在用户窄窗手动展开时触发）；④ 拖拽期每次 pointermove 都同步 `localStorage.setItem`（无节流），量小但非必要。

### 5. a11y —— **有条件通过**

抽查 10+ 控件结论：

| 控件 | 结论 | 证据 |
|---|---|---|
| AppBar ⌘K | 有可见文本“⌘K”+ `sr-only` 名称（可访问名成立） | `AppBar.tsx:258-270` |
| AppBar info / more | `aria-label` 必填 | `AppBar.tsx:282,318` |
| MenuBar 7 个触发器 | 可见文本即名称；`aria-haspopup/expanded/controls` 由 G0 Menu 注入 | `MenuBar.tsx:247-263`、`Menu.tsx:168-183` |
| 命令区 14 按钮 | `aria-label` + `aria-keyshortcuts` + `data-disabled-reason` + 原生 `disabled` | `CommandBar.tsx:115-149` |
| 命令区折叠按钮 | `aria-expanded`；keyshortcuts 用合法格式 | `CommandBar.tsx:153-161` |
| 左/右 dock 过滤/刷新/折叠 | `IconButton` 的 `label` 编译期必填 | `IconButton.tsx:23-31`；`PanelHost.tsx:241-264` |
| dock 折叠 rail 展开 | `IconButton` + `aria-expanded=false` | `PanelHost.tsx:197-204` |
| 时间线展开/收起/轨道 | 按钮有 label；进度条 `role=progressbar`，未知时省略 `aria-valuenow` | `TimelineDrawer.tsx:44-52,88,142-161` |
| 菜单项 | `menuitem/menuitemradio`、`aria-disabled`、禁用原因 `title` | `Menu.tsx:240-248` |
| 全部按钮扫描 | 37 个按钮，**0 个既无 aria-label 又无文本**（审查者临时探针实测） | `AppShell.test.tsx:355-366` 同口径 |
| 焦点环 / reduced-motion | 统一走 G0 `base.css:128,134`（`:focus-visible` + `prefers-reduced-motion`） | 继承，非 G1 自造 |

不通过项（P2，均已给出修法）：
- **菜单条无 roving tabindex**：7 个触发器 `tabIndex` 全为 `null`（实测 `[null×7]`），即 7 个独立 tab stop；与桌面菜单惯例（menubar 整体 1 个 tab stop，←/→ 在条内移动）不符，报告 §5 的“菜单…收于 G0 控件 roving”仅对 G0 `Menu` 内部成立，对 MenuBar 不成立。
- **`aria-keyshortcuts` 格式非法**：`AppBar.tsx:264` 用 `"⌘K"`、`CommandBar.tsx:124` 用 `formatShortcut()` 的 `"⇧⌘Z/⌥…"` 字形（`shellCommands.ts:59-67`）；ARIA 要求 `"Meta+K"`/`"Shift+Meta+Z"` 这类空格分隔键名。AT 会忽略。`CommandBar.tsx:158` 的 `"Shift+Meta+T"` 才是合法格式（前后不一致）。
- **状态栏消息区无 live region**：`StatusBar.tsx:161-173` 的 S8 只有 `title`/`data-kind`，错误/加载消息变化不会被读屏播报；只有 S1 的 `StatusPill`（`role=status`）会播报。
- **MOCK DATA 徽标对比度**：G1 原样复用旧 `MockDataBadge`（`AppBar.tsx:230`），其样式为遗留 Tailwind 调色板 `border-amber-500/60 bg-amber-500/20 text-amber-300`（`MockDataBadge.tsx:17-22`）——亮色主题下 `amber-300` 于浅底约 1.6–2.0:1，低于 G-8 的 4.5:1；且与 D-050 语义 token 体系不一致（`status-orange`）。
- 次要：dock 折叠按钮有 `aria-expanded` 无 `aria-controls`；页面无 `<h1>`（Panel 标题是 `h2`）；dock 用 `div` 而非 `aside`/`nav` 地标。

### 6. 纪律 —— **通过**

- **零新依赖**：`package.json`、`pnpm-lock.yaml` 无改动（`git status` clean）；G1 只 import `react`/`zustand`/`lucide-react` 与 G0 冻结层、既有 `cadStore`/`Viewport3D`。
- **零外链**：G1 源 0 个 `http(s)://`（仅测试 fixture 的 `127.0.0.1:7878`）；独立构建产物外链 0、`@font-face` 0。
- **无硬编码色**：`src/layout/**` + `uiStore` + `App.tsx` 内 hex/rgb/hsl = 0（唯一非语义色来自被复用的旧 `MockDataBadge`，非 G1 写域）。
- **dist/清单零改动**：`apps/workbench-ui/dist`（tracked）clean、`prebuilt.integrity` 无 diff；`index.html`（C5）clean。
- **白名单**：G1 交付期 tracked 改动只有 `App.tsx` + `App.test.tsx`（与 `logs/quality-greps.log §1` 自述一致）；当前树上其余 12 个 tracked 改动（`StatusPill/Dialog/Popover/NumberInput/Table/contracts/i18n/styles/tokens/tailwind.config`）经 diff 逐条判定为 **Lead 的 G0 六态扩展 + 其它 WP 的 review 修复**（含“review P1-2/P1-3/P1-4”注释，非 G1 写域）。
- **测试改写登记**：旧 `App.test.tsx` 2 条用例 → 新 4 条，逐条登记在 REPORT §6.1；实测语义**未降级**：mock 零网络（`App.test.tsx:44-87`，`fetchSpy` 未调用 ✓）、MOCK DATA 徽标原样（✓）、live 仅探测一次 health 且 URL/method 精确（`:89-113`，与旧断言逐字一致 ✓）、`backendStatus==="live"` ✓；新增 degraded（`:115-136`）与 ⌘K 诚实 toast（`:138-151`）。旧断言 `MOCK MODE` / `AETHER-CAD L6` 被替换为 `data-status`/testid（计划 §6 明确授权），已在 REPORT 登记，不属静默删除。

### 7. 报告准确性 —— **有条件通过（4 处不实，核心数字全对）**

| 报告位置 | 声称 | 实测 | 结论 |
|---|---|---|---|
| §0/§1.2/§7 | 19 文件、3,544 行、824 行/38 条、82 词条、App 212→56、JS 826.56 kB | 均逐项复算一致 | ✓ |
| §7 第 2 行 / §9.8 / 附录 | “全仓 tsc 3 error，**全部在** G6 `features/delivery/DeliveryPanel.tsx`” | 作者自己的 `logs/tsc.log` 显示 3 error 分属 `src/api/errors.ts`、`src/commands/icons.ts`、`src/features/delivery/DeliveryPanel.tsx`；审查者 23:39 复测为 2 error 且均在 `src/commands/**` | ✗ 归因错误（不影响 G1 结论） |
| §2 / §6.2 | 布局记忆“13 字段” | 实际持久 **10 个 key**（9 个可变字段 + version） | ✗ 数字错 |
| §9.2 | “命令按钮/**rail** 行高接到 `densityMetrics()`” | `densityMetrics().commandButton` 已用于命令按钮（`CommandBar.tsx:77,135`）；`rowHeight`/`dockRail` **从未被消费**（collapsed rail 宽度固定 28，与 density 无关） | ✗ 只接了 1/3 |
| §5 | “菜单…收于 G0 控件 roving（Tab 顺序）” | MenuBar 触发器 0 个 tabIndex（7 个 tab stop） | ✗ 过度声明 |
| §9.9/§9.10/§9.6/§9.5/§9.11 | 限制声明 | 逐条实测属实（jsdom 不触发自动折叠但触发 clamp；边数 `—`；mock 徽标仅 AppBar；←/→ 在菜单打开时不切类） | ✓ |
| §7 CSS 体积 48.93 kB | — | 当前 50.24 kB（交付后并行 WP 改了 `styles/**`） | 非 G1 责任，记录即可 |

### 8. 下游风险（G2/G3/G4/G5 是否被外壳卡住）—— **不通过（G2 通道）；G3/G4/G5 通过**

- **G3 视口**：`AppShell.tsx:31,118` 只有一行 `import { Viewport3D } from "../components/Viewport3D"`；G3 新视口根节点为 `relative h-full w-full`（`features/viewport/Viewport3D.tsx:431`），可直接替换；`<main data-testid="viewport-region">` 的 min 480×320 与 relative 定位仍是线编辑器的理想容器。**接入 = 1 行 import + 2 处测试 mock 路径**（`layout/AppShell.test.tsx:16`、`src/App.test.tsx:15`），与报告 §10.2 一致 ✓。
- **G4/G5 面板**：只需 `registerPanel`（G4 已按此产出 slot 包装器）✓；但 dock 标题/动作区不可定制、面板尺寸/折叠字段被忽略（见维度 2）→ 是“可用但受限”。
- **G2 命令层 —— 被卡住（P1）**：
  1. G2 代码里**没有任何 `CommandBus` 实现**（`grep -rn "CommandBus" src/commands src/features` 无结果）；G2 走自己的 `CommandRegistry.dispatch` + `commands/host.ts` 能力注册 + `commands/overlays.ts` 覆盖层状态。报告 §10.1 的“G2 完成后在 main.tsx 传总线”**没有对应的现成对象**，W4 必须写适配器（`canRun→registry.get` 的可用性、`run→dispatch`、`subscribe→registry.bump`）。
  2. **外壳无挂载点**：`AppShell` 的 props 只有 `commandBus`（`AppShell.tsx:46-49`），没有 children/overlay slot；而 G2 的 `CommandLayer.tsx:1-12` 明确要求“The Lead mounts this once inside the new shell（含 `<LineEditor/>` 放进视口容器）”。`LineEditor` 需要在 `relative` 视口内绝对定位（`features/line-editor/LineEditor.tsx:6` 示例 `absolute bottom-2 left-2`），外壳不提供插入点 → **必须改 `AppShell.tsx`** 才能接线。
  3. **命令 id 大范围漂移**：G1 目录 `shellCommands.ts:95-266` 共 **50 个菜单项**（46 个 G0 `titleKey` + 4 个 shell 本地 `labelKey`）；与 G2 当前 `commands/catalog.ts`（审查时 **90 个 id**，仍在增长）对照：**菜单 29/50 可对上、21 个缺失**（缺失集中在 file 全部 5 项、edit 全部 6 项、`view.isometric/wireframe/section`、`model.sketch/surface`、`inspect.mass/volume/area`、`deliver.export`、`menu.shortcuts`；G2 对应改为 `file.open`、`edit.undo/redo`、`view.display.*`、`view.section.toggle`、`model.nurbs`、`inspect.massProperties`、`deliver.export.panel/.stp`、`help.shortcuts`）；命令区 14 个 id **12/14** 对上（缺 `model.surface`→`model.nurbs`、`deliver.export`→`deliver.export.panel/.stp/.stl/.igs`）；G1 的 `COMMAND_PALETTE_OPEN="command.palette.open"`（`layout/commandBus.ts:42`）在 G2 目录中**不存在**（G2 为 `help.palette`）。若 W4 只注入适配器不 remap，菜单条 21 项变“未知命令/禁用”、AppBar ⌘K 按钮点到 missing。映射表必须在 G2 catalog 定稿后一次性生成（当前仍在变）。
  4. 双击 toast 风险：G1 的 `useShellCommands.execute` 自带 catch→error toast（`commandBus.ts:98-115`），G2 `dispatch` 已把失败转成 warning toast（`registry.ts` dispatch 分支）；适配器直接透传会造成双提示。
- G6 诊断中心：状态栏当前只读、无点击/宿主（`StatusBar.tsx` 全文，报告 §9.7 已声明），G6 若想“点状态栏开诊断”必须改外壳；属已登记限制。

---

## ④ 问题分级

### P0（阻塞，必须修）
- **无**。

### P1（集成/红线前必须修；共 3 项）

| # | 问题 | 证据 | 影响 | 修法 |
|---|---|---|---|---|
| P1-1 | **G2 命令层与外壳接线断裂**：G2 无 `CommandBus` 实现；外壳无 `CommandLayer`/`LineEditor` 挂载点；G1 的 50 个菜单项有 21 个、14 个命令区 id 有 2 个与 G2 注册表不一致，⌘K 命令 id 不存在 | `AppShell.tsx:46-49`（仅 commandBus prop）、`CommandLayer.tsx:1-12`、`grep CommandBus src/commands = 空`、`layout/commandBus.ts:42` vs `commands/catalog.ts`（审查时 90 ids，无 command.palette.open）、`shellCommands.ts:95-266` | W4 后菜单条/命令区仍全禁用或“未知命令”，⌘K 按钮失效；“G2 只需传 bus”的结论不成立 | W4 增加 `layout/commandBusAdapter.ts`：`canRun(id)=registry.get(id)?{enabled:resolved state…}:{enabled:false,reason:"未注册"}`、`run(id)=registry.dispatch(id)`、`subscribe=registry.subscribe`；外壳增加一个 `overlayHost`/children 挂载点（或由 `main.tsx` 渲染 `CommandLayer` + 在 `<main>` 内嵌 `LineEditor`，需给 AppShell 加可选 slot）；G1 目录与 G2 目录做**一次性 id 映射表**（保留 G1 稳定 id 更利于菜单/快捷键一致性），并在 REPORT 更新 §8.1 |
| P1-2 | **mock 数据被渲染成绿色成功态**（违反 C12 “unknown 不得显示为绿” + 05 §6.1 诚实性） | `useStatusDigest.ts:198-205`（未看 `mockMode`）；临时探针实测 mock 态 `data-state="true"`、`text-status-green`、文本“水密”；`AppShell.test.tsx:114-120` 固化该行为 | mock 模式下用户看到绿色“水密 / 警告 0 / 4/4 步”，会把伪造场景当真实结果（产品核心诚实性红线） | `deriveStatusDigest` 在 `input.mockMode` 时把 S6 强制 `unknown`（灰 + “未知（模拟）”），S2/S7 追加“（模拟）”或 `data-mock`；更新 `AppShell.test.tsx:114-120` 断言；REPORT §4 补 provenance 规则 |
| P1-3 | **内部波次/Phase 编号进入用户可见 UI** | `shellStrings.ts:34,131`（About 弹层正文“Phase 17 · GUI 深度重构 · WP-G1 应用外壳”，渲染在 `AppBar.tsx:290-303`）；`shellStrings.ts:83-99`（三处空态“G4 接入后…”）；`TimelineDrawer.tsx:101`（折叠轨道字面量 “G4” 徽标）；`shellStrings.ts:38`（“视口与面板将在后续波次接入”） | 交付给终端用户的界面暴露内部开发编号；G7 若直接打包即成为产品缺陷 | 改为面向用户的能力说明（如“构造历史”“属性检查器”；About 改为版本/构建/内核协议信息），把“待接入”替换为“当前不可用”+ 原因；加一条 G1/G7 的文案扫描断言（禁止 `G2/G4/G5`、`WP-`、`Phase` 出现在 i18n 值里） |

### P2（W4 收口清单；共 8 项）

| # | 问题 | file:line | 影响 | 修法 |
|---|---|---|---|---|
| P2-1 | 面板注册契约偏差：`RegisteredPanel` 与冻结 `PanelSlot` 不兼容（`titleKey` 变可选） | `panelApi.ts:74-81` vs `contracts.ts:144-159` | 未来任何 `const s: PanelSlot = getPanel(...)` 编译失败；“契约一致”声明不实 | 让 `RegisteredPanel` 保持 `PanelSlot` 兼容（`titleKey` 必填，缺失时注册即抛错），或新增 `toPanelSlot()` 适配函数并在 REPORT 澄清 |
| P2-2 | 面板注册暴露的 5 个 chrome 字段全部被忽略 | `panelApi.ts:61-66,135-140`；`PanelHost.tsx:98-144`（只用 order/id/component/titleKey/icon） | G4/G5 传 `defaultSizePx/collapsible/defaultCollapsed/persistKey` 静默无效 | 要么在 `SideDock`/`PanelSlotHost` 接线（size 初值、默认折叠、tab 持久化），要么从 API 删除并声明“G1 不支持面板自定 chrome” |
| P2-3 | 状态栏 S4/边计数无数据注入 seam，G3 接不进来 | `useStatusDigest.ts:229-233`（硬编码）、`StatusBar.tsx:102-122`；只读 `cadStore` | S4 `X — Y — Z —` 与 S5 `—边` 在 G3 完成后仍是永久未知，除非改外壳或给 cadStore 加字段（D-049 不允许轻改） | 外壳读一个只读 `viewportStore`/`selectionStore` 适配器（或由 G3 提供 `registerStatusSource` 回调），G1 预留可选 subscribe seam |
| P2-4 | 菜单条无 roving tabindex（7 个 tab stop） | `MenuBar.tsx:247-263`（无 `tabIndex`） | 键盘用户 Tab 需穿过 7 个菜单项，不符合桌面 menubar 惯例；报告 §5 声明过度 | 给触发器加 `tabIndex={openCategory===c||focused===c?0:-1}` + ←/→ 维护焦点（已有 `moveCategoryFocus` 可直接复用） |
| P2-5 | `aria-keyshortcuts` 格式非法（字形） | `AppBar.tsx:264`（"⌘K"）、`CommandBar.tsx:124`（`formatShortcut` 产物 `"⇧⌘Z"` 等） | 读屏/辅助技术忽略快捷键信息 | 新增 `formatAriaKeyshortcuts()` 输出 `"Meta+K"`/`"Shift+Meta+Z"`，展示仍用字形 `Kbd` |
| P2-6 | 状态栏消息无 live region | `StatusBar.tsx:161-173` | 错误/降级消息对读屏用户静默 | S8 加 `role="status" aria-live="polite"`（错误时 `assertive`） |
| P2-7 | 窗口 <960 手动展开可把双 dock 强制打开，视口被裁到 <480 且不可滚动 | `AppShell.tsx:81-87`（`docksForcedOpen` 无条件生效）、`:104`（`overflow-hidden`） | 用户在窄窗点“展开”后右 dock/视口被裁切，无横向滚动条 | 强制展开时若 `width < viewportMin + Σdock`，改为“只展开被点的一侧”或允许 workspace `overflow-x-auto`；补纯函数测试 |
| P2-8 | MOCK DATA 徽标非语义色，亮色主题对比度不足 | `AppBar.tsx:230`、`MockDataBadge.tsx:17-22`（`amber-300` on `amber-500/20`） | G-8 正文 4.5:1 不达；与 D-050 token 体系不一致 | 用 G0 `Badge`/`StatusPill` 语义 token 重做（保留 `data-testid`/文本不变），或给旧徽标加 light 主题专属类 |

### P3（记录，不阻塞；共 8 项）
1. `panelMemory.ts:118-119` 解析忽略 `parsed.version`，未来不兼容结构无迁移信号。
2. `useLayoutMemory.ts:38-41` 在 render 阶段写 zustand（现仅因 `AppShell` 是 uiStore 最早订阅者才安全），建议移到 `useLayoutEffect` 或惰性 init 函数。
3. `uiStore.ts:30-32,103-107` 的 `activePanelTab`/`commandPaletteOpen` 是死字段（`PanelHost` 用局部 `useState`；G2 用 `commands/overlays.ts`）；uiStore 注释“G2 consumes it”不实。
4. `shellStrings.ts` 82 键中约 10 条从未使用（`stage.aria/status.coordinatesUnknown/status.selectionLabel/status.warningsUnknown/status.liveDetail/menu.theme/menu.density/menu.panels/menu.language/app.title/unsaved.dot`）；迁移 i18n 时会带走死键。
5. `useStatusDigest.ts:220` 只有 `lastError` 被判为 error；`meshLoadError/anchorsSyncError` 消息显示为 info（`data-kind=info`），严重度映射不完整。
6. 密度只改命令按钮高度 28/30（`CommandBar.tsx:135`）；`shellMetrics.ts:92-100` 的 `rowHeight/dockRail` 未接线（报告 §9.2 过度声明）。
7. `TimelineDrawer.tsx:85-95` 22px 折叠轨道内放 22px `IconButton`（含 1px 上边框，约 1px 越界）；`CommandBar.tsx:95,135` 折叠 26px 内放 28px 按钮（2px 越界）——高 DPI 目检时留意。
8. `iconRegistry.ts:73-133` 是闭合白名单：G4 示例用 `icon:"History"`（`features/tree/FeatureTreeSlotPanel.tsx:18`）会被解析为 `undefined`（静默无图标）。

---

## ⑤ 对集成（W4）的风险

按“是否必须改外壳才能接线”排序：

1. **G2 仍会被外壳卡住（P1-1，最高风险）**：`CommandLayer`（快捷键/⌘K/帮助/关于）与 `LineEditor` 没有挂载点；`CommandBus` 没有实现；id 漂移。W4 至少要做：写 bus 适配器、给 `AppShell` 加一个 overlay/children 槽位或改 `main.tsx` 挂 `CommandLayer`（`LineEditor` 必须进视口容器，故仍需外壳改动）、维护 G1→G2 id 映射。否则交付态命令区/菜单条持续全禁用（“诚实但不可用”）。
2. **mock 绿（P1-2）**：若不修，W5 截图验收的“三尺寸×两主题”截图中状态栏会出现“水密”绿点，与 MOCK DATA 徽标自相矛盾，G-7 诚实性对照表会被审查者打回。
3. **文案泄漏（P1-3）**：About 弹层、三处空态、时间线“G4”徽标会原样进入 G7 截图与最终 exe；G7 若忘记替换，产品界面会长期显示内部 WP 编号。
4. **视口替换**：真·1 行 import + 2 处 mock 路径；但替换后 `AppShell.test.tsx` 的 `getAllByTestId("resize-handle")` 数量（3）与“无 WebGL 时”的分支需要复核（G3 自带 fallback UI）。
5. **面板接线**：G4/G5 已按 `registerPanel` 写好 slot 包装器，但 W4 需要一个“面板引导”组件在启动时注册它们（目前无人调用 `registerPanel`）；同时注意 P2-1/P2-2——不要依赖被忽略的 `defaultSizePx` 等字段。
6. **状态栏 seam（P2-3）**：G3 想要真实坐标/边选择、G6 想要诊断入口，都需要外壳开 readonly source slot；建议 W4 一次性预留，避免 W5 再改 `StatusBar`。
7. **不要回归的既有约束**：`AppShell` 高度 26/26/44/24/88 有 23 条测试钉住；新增 overlay 挂载点不得改变 `[data-testid=resize-handle]` 数量与 `data-*` 属性；`App.test.tsx` 的 mock 零网络 / live 仅一次 health 语义必须保留（新增 `CommandLayer` 若在挂载时发请求会破坏它）。

---

## ⑥ 结论

**WP-G1 的“外壳本身”是合格的工程交付**：尺寸/响应式在真实浏览器上逐像素对得上 §1.4，视口最小约束在 960/1024/1280/1440 全部成立；面板注册 API 的并发语义（排序、稳定快照、陈旧注销 no-op、0/1/多面板）实现干净且有测试；布局记忆对坏 JSON/StrictMode/超界输入有防御；写域、零依赖、零外链、dist 零改动、测试改写登记等纪律项全部通过；报告的核心数字（19 文件 / 3544 行 / 38 测试 / 212→56 / 826.56 kB）经复算无一虚报。

**但尚不能签发“可信”**：三项 P1 里有两项是产品诚实性/文案红线（mock 绿色水密、内部 Phase/WP 编号进入 UI），一项是真正的集成断裂（G2 无 bus 实现、外壳无挂载点、21/50 菜单 id + 2/14 命令区 id 漂移）；另有 8 项 P2 涉及面板契约、状态栏数据 seam、a11y 规范与窄窗健壮性。这些都不是“重写外壳”级别的问题，但都必须在 W4 收口时被显式处理。

**判定：有条件可信**。建议 Lead 将 §④ 的 P1-1/P1-2/P1-3 挂到 W4 任务板（P1-1 可拆“适配器”“外壳挂载点”“id 映射”三张卡），P2 全部进 W4 收口清单；完成后本审查者可按同一命令集复验并改判“可信”。

---

## 附：审查者复现命令索引（无作者日志依赖）

```bash
# 1) 类型（全仓；G1 作用域 = 无 src/layout|uiStore|App 错误）
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit

# 2) G1 作用域测试（4 文件 / 38 条）
node "$PNPM" --dir apps/workbench-ui exec vitest run src/layout src/App.test.tsx

# 3) 全树快照（用于区分“谁的红”：本次 23:39 为 G4 timeline/probe 1 条；23:58 复测 518/518 绿）
node "$PNPM" --dir apps/workbench-ui exec vitest run

# 4) 仓库外生产构建（JS 826.56 kB / CSS 50.24 kB）
node "$PNPM" --dir apps/workbench-ui exec vite build --outDir C:/Users/zsfzr/AppData/Local/Temp/g1_review_build --emptyOutDir

# 5) 离线不变量（外链 0 / @font-face 0 / C5 标题与 #root 在）
grep -oE "https?://[a-zA-Z0-9./_-]+" <out>/assets/*.js <out>/index.html | grep -vE "127\.0\.0\.1|w3\.org|react\.dev"
grep -c "@font-face" <out>/assets/*.css

# 6) 写域/纪律
git status --porcelain            # 仅 App.tsx / App.test.tsx 属 G1；dist/manifest/package/lock/index.html clean

# 7) 真实浏览器布局（仓库外临时探针：构建产物 + 只读测量脚本；已删除，仓库未改动）
#    headless Chrome --window-size / --virtual-time-budget，读 scrollWidth / rect：
#    1440/1280/1024 × zh/en：无横向溢出、命令区 0 裁切、视口 840×573 / 693×413 / 539×413、dock 280+320 / 280+307 / 225+260
```

- 审查期间仓库**零写入**（临时探针文件与构建产物均在仓库外，且已清理）；本文件为唯一新增。
- 全树并行 WP 状态：审查开始（23:39）红 = G2 `src/commands/**` 2 个 tsc 错 + G4 `features/timeline/probe.test.ts` 1 失败；审查结束（23:58）已全绿（63 files / 518 tests）。G1 的 4 个测试文件在两个时点均全绿。

---

## ⑦ 修复后复审（W4 集成落地 @ `4cb334e`，2026-12-09 02:15）

- **复审方式**：只读验证，按要求**未跑 build/cargo**（三构建门禁由 Lead 后台执行）。`git log`：G1+集成落于 `fb806e1`，其后 `4b1a552`/`d20954c` 仅动 G2/layout 菜单徽标；当前工作树改动只涉及 docs/日志，G1 源码无未提交变更。
- **实测**：`tsc --noEmit` **exit 0（0 error，G1 作用域 0）**；定向 `vitest run src/layout src/App.test.tsx src/integration src/commands/shellBus.test.ts` = **6 files / 49 tests 全绿**（G1 仍 23+7+4+4=38）。

### ⑦.1 P1 关闭判定（三点均可关闭，无 P1 残留）

| 原 P1 | 判定 | 证据（全部为审查者实读/实跑） |
|---|---|---|
| **P1-1 命令层接线断裂** | **关闭** | ① 注入：`src/main.tsx:16-25` 以 `<App commandBus={commandBus}/>` + `<WorkbenchRuntime/>` 组合，`commands/shellBus.ts` 提供 `createCommandBus`（`run→registry.dispatch`、`canRun→commandAvailabilityFor`、`subscribe→registry.subscribe`）；② 映射：`SHELL_COMMAND_ALIASES` 17 条，G2 catalog 实为 **90 id**（Lead 消息写 86，实际已增长）；**命令区 14/14 命中**，**菜单 50 项中 44 项命中**，余 6 项（`menu.new/cut/copy/paste/selectAll`、`model.sketch`）走"不在 G2 命令目录中"的**显式禁用原因**（`shellBus.ts:73-92`，`:82` 为原因文案），无静默 no-op；⌘K 的 `command.palette.open`→`help.palette` ✓；③ 挂载：`WorkbenchRuntime.tsx:88-120` 注册面板、`:125-164` 注册 panels/timeline/commandBar/inspector/tree/delivery/diagnostics 宿主、`:259` 挂 `CommandLayer host={host}`；`WorkbenchViewport.tsx:30-38,41-52` 在 engine ready 注册 `viewport/filter` 宿主并把 `LineEditor` 放进 `<main relative>`；④ 外壳侧逻辑未变：`MenuBar.tsx:97`、`CommandBar.tsx:112` 仍经 `useShellCommands.availability→canRun`；⑤ pending→live：`commands/hostContract.test.ts:35-61` 证明宿主就绪后 `view.fit/view.section.on/inspect.measure` 变 live，同时 `inspect.dfm` 仍 pending（诚实）；`integration.test.tsx` 证明 ⌘K 打开真实 palette、宿主对象发布、面板随卸载清空 |
| **P1-2 mock 绿色** | **关闭** | `layout/useStatusDigest.ts:198-203`：`activeStep === undefined \|\| input.mockMode` → `"unknown"`（含注释"Mock data is fabricated…"）；`AppShell.test.tsx:118` 断言已改 `data-state="unknown"` 并注明 G1 review P1-2；定向测试全绿；mock 徽标仍 `unknown` 灰，无其他绿色 mock 通道 |
| **P1-3 内部编号入 UI** | **关闭（主诉）** | `shellStrings.ts`：`about.body`→"离线参数化 CAD 工作台"、`about.wave`→"产品默认构建（OCCT）· 内核能力以实时探测为准"、三处 dock 空态→用户文案（"还没有构造历史/未选择对象/还没有可回放的步骤"）、`panel.filter/refresh`→"过滤/刷新"；`TimelineDrawer.tsx:101` 的 "G4" 徽标→`panel.timelineShort`="时间线"；EN 镜像同步；G4 `features/tree/labels.ts:33` 已改"只读 · 编辑功能未开放"（`TreeToolbar.tsx:7` 的 G4b 仅源码注释，非 UI） |

### ⑦.2 面板注册与 `data-testid` 契约是否仍冻结 —— **是**

- 注册（`integration/WorkbenchRuntime.tsx:88-120`）：**左 dock 2 面板**（`feature-tree` order 10 / `code-editor` order 20）、**右 dock 1 面板**（`inspector`，参数表作为其内嵌第二 tab）、**底 dock 1 面板**（`timeline`）；`integration.test.tsx:45-56` 断言三段注册与卸载清空，并已验证 live 渲染。诊断/交付/能力/导入为 Dialog 覆盖层，不占 dock，符合原设计。
- `data-testid` 契约：`app-shell / appbar / menubar / commandbar / statusbar / left-dock / right-dock / viewport-region / timeline-drawer / panel-slot-{left,right,bottom}` 及 `data-count/data-panel-id/data-stage/data-density/data-*-collapsed` **全部保留**（`AppShell.test.tsx` 23 条原断言未改仍绿）；新增 `viewport-host`/`line-editor-host` 为**增量**，不重命名/不删除既有 testid。`layout/panelApi.ts` 导出与签名未变（`registerPanel:150`、`getPanels:186`、`useRegisteredPanels:205`）；`AppShell` 仅把视口挂载从旧 `components/Viewport3D` 换为 `integration/WorkbenchViewport`（渲染层替换，非接口变更），`min-w-[480px] min-h-[320px]` 仍在 `AppShell.tsx:116`。

### ⑦.3 复审新发现（均为 P2，不阻塞；但建议进 W4 收口）

1. **P2-新1（P1-3 修复的副作用，回归）**：dock 标题行"过滤/刷新"删掉原因后仍是 `disabled`（`PanelHost.tsx:242-256`，`title` 只剩"过滤/刷新"）→ 违反 §5.1#5"禁用必须给原因"的诚实性口径（原报告 §8.2 的"等待 G4"理由也一并消失）；同时 G4 已提供冻结 seam `features/tree/filterApi.ts`（`registerFeatureTreeFilterController/focusFeatureTreeFilter`）却**零消费者**（`grep` 仅 features/tree 内部）→ 真实过滤能力存在但外壳按钮永久禁用。修法：左 dock 过滤按钮接 `focusFeatureTreeFilter()`（无面板时保持禁用+原因），刷新按钮删除或接 refresh seam。
2. **P2-新2（既有 seam 仍未闭合）**：`uiStore.activePanelTab` 现被 W4 写入（`WorkbenchRuntime.tsx:152,159` 的 `inspect.parameters`/`inspect.tree` 宿主），但 `PanelSlotHost` 仍用局部 `useState`（`PanelHost.tsx:81,84`），全仓无其它读取点 → 左 dock 双面板时 `检查→特征树` 命令不会切到特征树 tab（只展开 dock）。修法：`PanelSlotHost` 的 `activeId` 改为读/写 `uiStore.activePanelTab[slot]`。
3. **P3 残留**：`shellStrings.ts:72/165` 的 `status.selectionTitle` 仍含"G3 视口"（悬停 tooltip，用户可见）；`shellStrings.ts:40/137` 的 `command.notWired` 仍含"G2"（仅无 bus 的测试/嵌入路径可达，生产 `main.tsx` 必注入）；`WorkbenchRuntime.tsx:16` 头注释声称"palette open-state bridge to uiStore"，实际无此桥（`uiStore.commandPaletteOpen` 仍零消费）。
4. **原 P2 抽查未变**（不因 W4 而升级）：`RegisteredPanel` 契约偏差、5 个 chrome 字段被忽略、MenuBar 无 roving tabindex（`MenuBar.tsx` 仍无 `tabIndex`）、`aria-keyshortcuts` 仍为字形（`AppBar.tsx:264`、`CommandBar.tsx:124`）、状态栏无 `aria-live`、MOCK 徽标仍 `amber-*` 硬编码（`MockDataBadge.tsx:16`）、窄窗强制展开未修。

### ⑦.4 复审结论

**§① 的原判定与 P0/P1 结论不修改**；本次修复后：**P1-1 / P1-2 / P1-3 全部可判关闭，无 P1 残留**。面板注册（左 2 / 右 1 / 底 1）与 `data-testid` 契约确认仍冻结，G4/G5 接入方式未被破坏；命令区 14/14、菜单 44/50 映射到真实 G2 命令，其余 6 项有显式诚实原因。剩余为 2 项 W4 期间新发现 P2（过滤/刷新无因禁用且 G4 filter seam 未接、`activePanelTab` 写入不读）与既有 P2/P3，均不阻塞。建议 Lead 在 W4 收口清单追加 P2-新1、P2-新2 后即可签发**可信**。
