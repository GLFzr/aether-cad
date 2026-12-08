# WP-G1 · 应用外壳 — 交付报告

| 项 | 值 |
|---|---|
| 工作包 | WP-G1（Phase 17 GUI 深度重构 · W2） |
| 状态 | **完成**（G1 作用域 `tsc --noEmit` 0 错；G1 测试 38/38 绿；生产构建成功；dist/清单/cargo 未动；全仓快照的残余错误/失败均属并行 WP） |
| 日期 | 2026-12-08 |
| 依据 | `docs/GUI_OVERHAUL_PLAN.md` §3/§4/§5/§7；`03_industrial_cad_ux_patterns.md` §1.3/§1.4/§2.1/§6；`02_macos_design_language.md` §3.3/§3.7/§4.2/§4.6/§4.7/§4.18；`WP-G0/REPORT.md`（冻结契约） |
| 写域 | `apps/workbench-ui/src/layout/**`（新建 19 文件）、`src/store/uiStore.ts`、`src/App.tsx`、`src/App.test.tsx`、`docs/evidence/gui_waves/WP-G1/**` |
| 规模 | 生产源码 **3,544 行**（layout 19 文件 + uiStore + App）；测试 **824 行 / 38 条** |
| 依赖 | 只 import G0 冻结层（`components/primitives`、`design/{contracts,theme}`、`i18n`）与既有 `cadStore`/`Viewport3D`；**零新增依赖** |

---

## 0. 摘要（给 Lead 的 7 行）

1. **旧 212 行 App.tsx → 56 行纯编排**：只剩「mock 零网络 / live 探测一次 health」两条启动语义 + 注入 `commandBus`；窗口骨架迁到 `layout/AppShell.tsx`。
2. **四类 chrome + 三块 dock 全部按 §4 线框落地**：AppBar 26 / MenuBar 26 / CommandBar 44（折叠 26）/ 左 280 / 右 320 / 时间线 88（展开 200、折叠 22 轨道）/ 状态栏 24；视口中心区**继续渲染旧 `Viewport3D`**（G3 集成时一行替换）。
3. **命令三通道的 G1 部分已可交互**：菜单条（7 类，G0 `Menu`，Alt/←→/Esc）、命令区（阶段 segmented + 14 个高频命令 + ⌘⇧T 折叠）、⌘K 按钮（发 `command.palette.open`）。**未注入 `commandBus` 时全部命令禁用并带诚实原因「命令层将由 G2 接入」**，不伪造可用。
4. **面板注册 API 已冻结**（`layout/panelApi.ts`）：`registerPanel/getPanels/useRegisteredPanels`；0/1/多面板分别渲染空态/裸面板/G0 `Tabs`。G4/G5 直接注册即可。
5. **布局记忆**：`aether.ui.layout`（宽度/折叠/阶段/密度/时间线高度/命令区折叠），首帧同步恢复（无布局闪烁），键盘/拖拽 resize 都会写回；`data-density` 已挂到 `<html>` 供后续 WP 使用。
6. **诚实性**：状态栏 8 区全部有真实来源或显式未知（`步数 —` / `X — Y — Z —` / `0面 —边` / `未知` / `警告 —` / `—`），延迟无测量来源恒为 `—`；MOCK 徽标原样复用旧 `MockDataBadge`（testid 与文本未动）；`refused` 只留给能力判决，传输失败映射为 `degraded`。
7. **未动 dist/清单/cargo**；G0 及其他 WP 文件零改动（`git diff --name-only` 只有 App.tsx / App.test.tsx 两个 tracked 文件）。

---

## 1. 组件树与文件清单

### 1.1 DOM 组件树（`AppShell`）

```
App (src/App.tsx, 56 行：启动语义 + commandBus 透传)
└─ AppProviders (G0: ErrorBoundary → ThemeProvider → ToastProvider → i18n)
   └─ <div data-testid="app-shell">                    flex column, h-screen
      ├─ AppBar        26px  mat-chrome  z-chrome
      │   ├─ ◆ AETHER-CAD（app-brand）· DocumentName（未命名.aether + 预留未保存圆点）· MockDataBadge
      │   ├─ StatusPill（四态）+ 延迟占位（仅 live）
      │   └─ ⌘K 按钮 · Info Popover · More Menu（主题/密度/面板/语言/关于）
      ├─ MenuBar       26px  role="menubar"
      │   └─ 文件/编辑/视图/建模/检查/交付/帮助（每类 = G0 Menu + role=menuitem 触发器）
      ├─ CommandBar    44px（折叠 26）role="toolbar"
      │   ├─ SegmentedControl 建模|装配|检查|交付
      │   ├─ 14 × command 按钮（Icon + Kbd 单字母角标，enabled 来自 commandBus.canRun）
      │   └─ 折叠按钮（⌘⇧T 语义，aria-keyshortcuts 教学）
      ├─ <div data-testid="workspace"> flex row
      │   ├─ SideDock left   280 clamp(220,22vw,340)  Panel「设计历史」(mat-regular) → PanelSlotHost("left")
      │   ├─ <main data-testid="viewport-region"> min 480×320 → 旧 Viewport3D
      │   └─ SideDock right  320 clamp(260,24vw,380)  Panel「属性检查器」(mat-chrome 不透明) → PanelSlotHost("right")
      ├─ TimelineDrawer 88 / 200 / 22px 轨道  Panel「时间线」→ PanelSlotHost("bottom")
      └─ StatusBar     24px  role="contentinfo"  8 分区（S1…S8）
```

### 1.2 文件清单（新建 19 + 改写 2）

| 文件 | 行 | 职责 |
|---|---:|---|
| `src/layout/AppShell.tsx` | 133 | 骨架排版、响应式 dock 计算、布局记忆/密度挂载、视口挂载点 |
| `src/layout/AppBar.tsx` | 329 | 26px 顶栏；`DocumentName`（预留 dirty）；后端四态 pill + 延迟占位；⌘K/信息/MOCK/更多菜单 |
| `src/layout/MenuBar.tsx` | 269 | 26px 自绘菜单条（7 类）、职责映射到 commandBus、Alt/←→/Home/End/Esc |
| `src/layout/CommandBar.tsx` | 164 | 44px 命令区：阶段 segmented + 14 命令按钮 + 折叠 |
| `src/layout/PanelHost.tsx` | 278 | `PanelSlotHost`（空态/单面板/Tabs）+ `SideDock`（ResizablePanel + 折叠 rail + 占位动作） |
| `src/layout/TimelineDrawer.tsx` | 177 | 底部抽屉 88/200/22，只读步进轨道（真实 `steps/activeStepIndex`） |
| `src/layout/StatusBar.tsx` | 181 | 24px 状态栏 8 分区 + 三重编码水密态 |
| `src/layout/useStatusDigest.ts` | 280 | 纯函数 `deriveStatusDigest` + `useStatusDigest`（状态栏唯一数据边界） |
| `src/layout/panelApi.ts` | 226 | **冻结**面板注册 API |
| `src/layout/panelMemory.ts` | 219 | 布局记忆模型/解析/读写（`aether.ui.layout`，可注入 storage） |
| `src/layout/shellMetrics.ts` | 161 | 外壳尺寸唯一真源（26/26/44/24/88/200/22/280/320/clamp/960/1280）+ 密度映射 |
| `src/layout/shellStrings.ts` | 227 | i18n 冻结期的外壳双语词条（zh/en 全量镜像，见 §9） |
| `src/layout/shellCommands.ts` | 299 | 菜单/命令区目录（id/titleKey/icon/defaultKeys）+ 快捷键格式化 |
| `src/layout/commandBus.ts` | 121 | **冻结** `CommandBus` seam + `useShellCommands`（缺失总线→禁用+诚实 toast） |
| `src/layout/iconRegistry.ts` | 138 | lucide 名字 → 组件（契约用字符串名，壳层解析） |
| `src/layout/useLayoutMemory.ts` | 70 | 首帧 hydrate + 变更持久化；`data-density` 同步 |
| `src/layout/useShellViewport.ts` | 27 | 窗口尺寸（jsdom 安全回退 1440×900） |
| `src/layout/workbenchStage.ts` | 22 | 阶段类型 `建模|装配|检查|交付` |
| `src/layout/layoutConstants.ts` | 12 | 记忆 schema 版本 |
| `src/store/uiStore.ts` | 155 | zustand：阶段/密度/宽度/折叠/面板 tab/命令面板开关 + hydrate/project |
| `src/App.tsx`（改写） | 56 | 纯编排（旧 212 行） |
| `src/App.test.tsx`（改写） | 152 | 4 条骨架集成测试 |
| `src/layout/AppShell.test.tsx` | 442 | 23 条外壳集成测试 |
| `src/layout/panelApi.test.ts` | 119 | 7 条注册 API 测试 |
| `src/layout/panelMemory.test.ts` | 111 | 4 条记忆测试 |

---

## 2. 尺寸 / 折叠 / 记忆对照表（↔ 03 §1.4）

| 区 | 03 §1.4 要求 | G1 实现 | 记忆字段 | 备注 |
|---|---|---|---|---|
| AppBar | 26px，不可折叠 | 26px（inline `height:26`；`SHELL_METRICS.appBarHeight`） | — | 03 §1.3 线框图标注 26 |
| 菜单条 | 26px，⌥ 临时隐藏 | 26px；Alt **聚焦**菜单条（不隐藏） | — | 「Alt 显隐」在本产品改为「Alt 聚焦」，避免与 G2 快捷键冲突 |
| 命令区 | 44px / 折叠 0，⌘⇧T | 44px / 折叠 **26px 图标行**（含阶段段与 14 图标） | `commandBarCollapsed` | §1.4 括号写明「仅 ⌘K 与图标行」，取该口径而非 0（0px 无展开入口，a11y 不可达） |
| 左 dock | 280 clamp(220, 22vw, 340)，折叠 0，3px 拖拽条 | 默认 280，渲染时 `clampDockWidth`；折叠 **28px rail**（可键盘展开） | `leftWidth` + `leftCollapsed` | 0px+3px 会困住键盘/读屏用户；rail 即原「边缘拖拽条」的可见化 |
| 右 dock | 320 clamp(260, 24vw, 380)，折叠 0 | 同上；**不透明** `Panel material="chrome"` | `rightWidth` + `rightCollapsed` | 02 §4.7：inspector 必须不透明 |
| 时间线抽屉 | 88 / 展开 200 / 折叠 22 轨道 | 88；`ResizablePanel` 88–240；展开按钮切 200；折叠 **22px** 轨道（真实步进位置） | `bottomHeight` + `bottomCollapsed` | 轨道宽度 = `(activeStepIndex+1)/steps`，无数据时不画填充 |
| 状态栏 | 24px，不可折叠 | 24px（plan §4 覆盖 token `--bar-status:22`） | — | 8 分区均可点/可读（G1 只读展示） |
| 视口 | ≥480×320 | `min-w-[480px] min-h-[320px]` | — | jsdom 无布局，G-4 截图在 W5 复核 |
| 布局记忆 | localStorage | `aether.ui.layout`，版本 1，首帧同步 hydrate | 13 字段 | 见 §4 |

**响应式规则（实现补充，写入注释）**
- 窗口 < **960px**（02 §4.6 侧栏自动折叠阈值）→ 两侧 dock 自动折叠为 rail；本会话内手动展开可覆盖，窗口恢复后重新armed。
- 两侧 dock 同时展开且窗口 < **1280px** → 命令区自动切图标模式（03 §1.4）。
- 宽度记忆保存「用户请求值」，渲染时按 `clamp(min, ratio·vw, max)` 收敛：窗口变窄不破坏记忆，窗口变宽自动恢复。

---

## 3. `panelApi` 冻结接口（供 G4/G5/G6）

```ts
// src/layout/panelApi.ts —— 冻结；字段/签名不得在后续 WP 改动
export interface PanelRegistration {
  readonly id: string;                        // 稳定注册键（禁用标题派生）
  readonly title: string;                     // 显示标题（titleKey 缺失时）
  readonly titleKey?: string;                 // 首选：G0 i18n key
  readonly icon?: string;                     // lucide 名字（iconRegistry 解析）
  readonly component: ComponentType;          // 面板体（壳层负责 chrome）
  readonly order?: number;                    // 同区升序（默认 0）
  readonly defaultSizePx?: number;            // 契约 PanelSlot 可选覆盖
  readonly minSizePx?: number;
  readonly maxSizePx?: number;
  readonly collapsible?: boolean;
  readonly defaultCollapsed?: boolean;
  readonly persistKey?: string;               // 默认 "panel.<id>"
}

export interface RegisteredPanel extends Omit<PanelSlot, "titleKey"> {
  readonly titleKey?: string;
  readonly title: string;
  readonly render: () => ReactNode;           // registerPanel 由 component 生成
}

export function registerPanel(slot: PanelSlotId, input: PanelRegistration): () => void;
export function getPanels(slot: PanelSlotId): readonly RegisteredPanel[]; // 稳定冻结数组
export function getPanel(slot: PanelSlotId, id: string): RegisteredPanel | undefined;
export function subscribePanels(listener: () => void): () => void;
export function useRegisteredPanels(slot: PanelSlotId): readonly RegisteredPanel[];
export function resetPanelRegistry(): void;   // 仅测试用（生产启动即为空）
```

语义保证（均有测试）：
1. `getPanels` 返回**稳定冻结数组**，只有变更加载新引用 → 可直接喂 `useSyncExternalStore`；
2. 排序 `order` 升序 → `id`；
3. 同 id 重复注册 = 替换；**旧 unregister 回调变 no-op**（热更新安全），unregister 幂等；
4. 空/单/多面板：`EmptyState` / 裸渲染（dock 独占唯一标题行，03 §1.5）/ `Tabs`+`TabPanel`；
5. 非法 id / 缺 component → 抛错（不静默丢面板）。

**集成示例（G4）**
```tsx
useEffect(() => registerPanel("left", {
  id: "tree.feature", titleKey: "inspect.tree", title: "设计历史",
  icon: "ListTree", order: 10, component: FeatureTreePanel,
}), []);
```

---

## 4. 状态栏数据来源与未知态策略

| 区 | 来源（只读 `cadStore`） | 有数据 | 无数据 / 未接线 |
|---|---|---|---|
| S1 后端 | `backendStatus/mockMode/backendUrl/lastError` | live → `LIVE 127.0.0.1:7878` + `延迟 —`；error → `degraded 连接失败`；mock → `unknown 模拟数据` | offline/syncing → `unknown` + 状态词 |
| S2 步数 | `steps.length` + `activeStepIndex` | `n/N 步` | `步数 —` |
| S3 单位 | 全局显示单位（当前恒 mm，无单位设置） | `mm` | — |
| S4 坐标 | **无来源**（视口 raycast 归 G3） | — | `X — Y — Z —`（`data-known=false`） |
| S5 选择 | `selectedFaceIds.length` | `n面` | 边：`—`（`data-edges-known=false`；契约无 edge selection，**不写成 0**） |
| S6 水密 | 活动步 `is_watertight` | `水密` / `非水密`（图标+文字+色三重编码） | `未知`（灰） |
| S7 警告 | `steps[].healing_warning != null` 计数 | `警告 0/1/…`（0 为真实计数） | `警告 —` |
| S8 消息 | `lastError → meshLoadError → anchorsSyncError → vlmReportMessage → mock 加载中` | 单行截断 + title 全文 | `—`（**不写「已就绪」**） |

**注：** 交付期间 Lead 把 `StatusKind` 由四态扩展为六态（新增 `library-only` / `absent`，并同步 `STATUS_KINDS`/`STATUS_LABEL_KEYS`/i18n/`StatusPill`，属 Lead 的契约扩展）。外壳的后端域只消费 `live/degraded/refused/unknown` 四态；新两态留给 G6 能力面，G1 不在后端连接状态上使用它们。

四态映射（`StatusKind`）：
- `live`＝真实内核已连通；`degraded`＝传输失败/降级可用性；`unknown`＝mock/offline/syncing（**mock 永不变绿**）；`refused` **不由外壳产生**（留给能力判决，避免把失败说成拒绝）。
- 延迟：health 响应无延迟字段 ⇒ 永远 `—`；接入真实测量（G6/内核）前不编造 `38ms`。

---

## 5. a11y 清单

| 项 | 实现 | 证据 |
|---|---|---|
| 图标按钮 100% 可访问名 | 全部用 `IconButton`（`label` 编译期必填）或原生 button + `aria-label` | 测试「labels every rendered button」扫描全部渲染按钮（>20，含 14 命令按钮与 7 菜单触发器） |
| 菜单语义 | `role=menubar` > `menuitem`（触发器，`aria-haspopup/expanded/controls`）> `menu`/`menuitem`/`menuitemradio`（G0） | 测试「opens a menu…」 |
| 菜单键盘 | Alt 聚焦、←/→ 切类、Home/End、Esc 关闭并回焦触发器 | 2 条测试 |
| 命令禁用可解释 | 原生 `disabled` + `title` + `data-disabled-reason`（诚实性规则） | 2 条测试 |
| 折叠控件 | `aria-expanded`/`aria-controls`（Panel/折叠按钮）；rail 展开按钮 `aria-expanded=false` | DOM 断言 |
| 状态栏语义 | `role="contentinfo"` + `aria-label`；水密态 `data-state` + 图标 + 文字 | 测试未知态 |
| 进度条 | `role="progressbar"` + `aria-valuemin/max/now`（未知时省略 `now`，`data-value=unknown`） | Timeline 测试 |
| 焦点环 | 统一走 G0 `base.css :focus-visible`（外壳不自造样式） | — |
| 输入框不被劫持 | Alt 处理器排除 INPUT/TEXTAREA/SELECT/contenteditable；全局无 Esc/方向键劫持 | 代码注释 + 测试 |
| Tab 顺序 | 唯一 tab stop 正常原生顺序；菜单/树/检查器收于 G0 控件 roving | — |
| 对比度 | 只用语义 token（`ink-1/2/3`、`status-*`），无硬编码 hex（grep=0） | quality-greps §4 |

---

## 6. 测试清单（新旧逐条）

### 6.1 `src/App.test.tsx`：2 旧语义保留 + 2 新增（旧断言 → 新断言）

| # | 旧断言（212 行壳） | 新断言（G1 壳） | 理由 |
|---|---|---|---|
| 1 | `getByTestId("mock-data-badge").textContent === "MOCK DATA"` | **原样保留**（复用旧 `MockDataBadge`） | 诚实标识不可删 |
| 2 | `getByText(/MOCK MODE/)`（旧顶栏按钮文案） | 后端 `StatusPill` `data-status="unknown"` 且文本含「模拟数据」 | 旧按钮被 AppBar 四态 pill 取代；不断言英文文案 |
| 3 | `getByText(/AETHER-CAD L6/)`（旧 header 品牌） | `getByTestId("app-brand")` 文本 `◆ AETHER-CAD` | plan §4 品牌为 `◆ AETHER-CAD`（L6 版本号从窗口 chrome 移出） |
| 4 | `fetchSpy` 未被调用 | **原样保留** | mock 零网络 |
| 5 | 新增 | 壳区 testid 全量存在（appbar/menubar/commandbar/statusbar/docks/viewport/timeline + 8 状态区） | 壳渲染判据 |
| 6 | 旧 live：mock 徽标为 null | **原样保留** | — |
| 7 | 旧 live：`backendStatus === "live"`、fetch 1 次、URL/method 精确 | **原样保留** | health 探测语义 |
| 8 | `getByText(/LIVE KERNEL/)` | `status-pill` `data-status="live"` 且文本含 `127.0.0.1:7878`；`appbar-latency` 含 `—` | 文案→属性；延迟不编造 |
| 9 | 新增 | health 失败 → `degraded`，且不存在 `refused`，消息区 `data-kind=error` | 诚实性 |
| 10 | 新增 | 无总线点 ⌘K → toast「命令层将由 G2 接入」且零网络 | 占位诚实 |

> **契约扩展说明**：交付期间 Lead 将 `StatusKind` 扩为六态（+`library-only`/`absent`）；G1 的后端域映射不变（只用四态），`StatusPill` 的新图标/颜色由 Lead 的 G0 patch 提供，G1 测试通过。

> 没有删除/跳过任何旧断言：2 条旧用例均保留并有等价或更严格的新断言；纯文案断言按计划 §6 改为 testid/属性断言（逐条登记于此）。

### 6.2 新增测试 36 条（34 条布局 + `App.test.tsx` 2 条新语义）

| 文件 | 条数 | 覆盖 |
|---|---:|---|
| `layout/AppShell.test.tsx` | 23 | 六条 chrome 高度（26/26/44/24）+ 抽屉 88/22 + 视口 min 480×320；未知态 `—/未知`（非 0）；mock 徽标 + mock 非绿 + 无假延迟；三处空态文案；面板注册/注销实时更新 slot；两面板 → Tabs；dock 折叠→写 `aether.ui.layout`→重挂恢复→展开；时间线折叠 22px + 真实 100% 步进；阶段切换写记忆；命令区折叠 26↔44；命令禁用原因（G2）；注入 bus 后 `canRun`/`run(id)`；⌘K 发 `command.palette.open`；菜单开/Esc/回焦/禁用原因；主题→`data-theme`+`aether.theme`、密度→`data-density`+记忆；Alt 聚焦 + ←→；信息弹层真实 mode/endpoint；键盘 resize 写宽度；全部按钮有可访问名；StrictMode 双挂载恢复记忆；手写快照 hydrate |
| `layout/panelApi.test.ts` | 7 | 空/注册/注销；排序 + 稳定快照；PanelSlot 字段归一；重复 id 替换 + 陈旧 unregister no-op；订阅通知 + reset；非法注册抛错；`useRegisteredPanels` hook |
| `layout/panelMemory.test.ts` | 4 | 默认值；13 字段 round-trip（真实 key）；损坏 JSON/非法字段逐字段修复 + 宽度 clamp；`toLayoutMemory/layoutMemoryEquals` |

### 6.3 回归影响

- 旧 `workbench.test.ts`（56）、G0 primitives（67）全绿（见 `logs/vitest-full.log`：G1 的 4 个文件全绿；全仓快照中失败项均属并行 WP 的 `src/features/**`）。
- `MockDataBadge`/`AutoParamPanel` 组件测试直接测组件，不经 App，不受 App 重写影响。

---

## 7. 实测命令与输出

| 步骤 | 命令 | 结果 | 日志 |
|---|---|---|---|
| 作用域类型 | `tsc --noEmit --strict … src/App.tsx src/App.test.tsx src/store/uiStore.ts <src/layout/*>` | **exit 0 / 0 error** | `logs/tsc-g1-scope.log` |
| 全仓类型（快照） | `pnpm exec tsc --noEmit` | 3 error，全部在 G6 的 `src/features/delivery/DeliveryPanel.tsx`（Lead 六态扩展后的接线中）；**G1 作用域 0 错** | `logs/tsc.log` |
| G1 单测 | `vitest run src/App.test.tsx src/layout` | **4 files / 38 tests / 38 passed（2.8s）** | `logs/vitest-g1.log` |
| 全仓单测（快照） | `vitest run` | 47 files / 365 tests，364 passed；1 失败在 G4 的 `src/features/timeline/probe.test.ts`（并行中），G1 4 个文件全绿 | `logs/vitest-full.log` |
| 生产构建（仓库外，仅验证） | `vite build --outDir C:/…/Temp/ui-build-g1 --emptyOutDir` | **成功 3.11s**；JS 826.56 kB / CSS 48.93 kB | `logs/vite-build.log` |
| 离线/诚实性断言 | 见日志 | 0 `@font-face`、0 外链资源（仅 127.0.0.1/ w3.org 命名空间/ react.dev 错误文档等**惰性字符串**）、C5 标题与 `id="root"` 保留、MOCK DATA 与三条空态文案存在、G1 源 0 硬编码 hex、禁用域 0 tracked 改动、dist/清单/依赖 0 改动 | `logs/quality-greps.log` |

> `cargo build/test`、dist 重建、清单重生成按约束留给 Lead（W4/G7）统一执行。

---

## 8. 未接线占位清单（谁等哪个 WP）

### 8.1 命令区 / 菜单条（全部经 `commandBus`，当前禁用原因「命令层将由 G2 接入」）

| 命令 id | 图标 | 角标 | 归属/接法 |
|---|---|---|---|
| `model.boolean` | Combine | B | G2 注册 execute（DSL 事务） |
| `model.hole` | CircleDot | H | G2 |
| `model.shell` | PackageOpen | ⇧S | G2 |
| `model.fillet` | Radius | R | G2 |
| `model.chamfer` | CornerUpRight | C | G2 |
| `model.pattern` | Grid3X3 | P | G2 |
| `model.mirror` | FlipHorizontal2 | M | G2 |
| `model.surface` | Waves | N | G2 |
| `model.gear` | Cog | ⇧G | G2（label 本地词条） |
| `model.thread` | Spline | ⇧T | G2（label 本地词条） |
| `inspect.measure` | Ruler | ⇧M | G2 分发 → G3 测量 |
| `inspect.interference` | ScanSearch | I | G2 → 后续能力 WP |
| `inspect.dfm` | Factory | D | G2 → 后续能力 WP |
| `deliver.export` | FileOutput | E | G2 分发 → G6 导出面板 |

菜单条另有：`menu.new/open/save/saveAs/preferences`、`menu.undo/redo/cut/copy/paste/selectAll`、`view.fit/zoomIn/zoomOut/front/top/right/isometric/wireframe/section/reset`、`model.sketch/extrude/revolve/rebuild`、`inspect.parameters/mass/volume/area/material/tolerance`、`deliver.import/drawing/diagnostics/capabilities`、`menu.shortcuts` —— 同样等 G2 注册。**id 已按上述冻结**，G2 直接采用（或由 Lead 一次性 remap 并更新本节）。

### 8.2 其他占位

| 元素 | 现状 | 等待 |
|---|---|---|
| 左 dock 标题行「过滤 / 刷新」 | 禁用，`title`=「过滤（G4 接入后启用）」 | G4 |
| `panel-slot-left` / `panel-slot-bottom` | 空态「G4 接入后显示构造特征树/时间线」 | G4 `registerPanel` |
| `panel-slot-right` | 空态「选择面/边或 G5 接入后显示参数」 | G5 |
| 文档未保存圆点 | `DocumentName dirty` API 已预留（默认隐藏） | G4 文本事务脏状态 |
| 状态栏 S4 坐标 / S5 边计数 | 恒 `—`（`data-known=false`） | G3 视口拾取 |
| 状态栏延迟 | 恒 `—` | 内核 health 返回延迟（Rust/G6） |
| ⌘K 面板本体 | G1 只发 `command.palette.open`；无总线时 toast | G2 |
| ⌘⇧T / ⌘K 等真实键绑定 | 外壳只做 `aria-keyshortcuts` 教学，不注册全局键 | G2 `shortcuts/**`（避免双绑定） |
| 时间线步进/回滚/播放 | 只读真实步进位置；无播放按钮 | G4 |
| Viewport | 仍 `components/Viewport3D.tsx` | G3 集成替换 |
| 主题/密度/语言/面板显隐/关于 | **已接线可用** | — |

---

## 9. 已知限制（如实记录）

1. **i18n 冻结**：外壳自有 **82 个词条**（阶段名、空态、禁用原因、状态区标签等）放在 `layout/shellStrings.ts`（zh/en 全量镜像），未写入 `src/i18n/**`。Lead 解冻后需机械迁移（见文件头注释）；现有 G0 key（菜单类/单位/状态词）优先复用。
2. **密度只作用于外壳自有尺寸**：G0 primitives 的行高固定 24（token 默认 compact 语义），G1 不改 G0；`data-density` 已挂 `<html>`，后续控件可据此收敛。G1 内已将命令按钮/rail 行高接到 `densityMetrics()`（compact 28/regular 30，token 联动 `--row-compact/--row-regular`）。
3. **折叠 dock = 28px rail（非 0px）**、**命令区折叠 = 26px 图标行（非 0px）**：为保持键盘可达与展开入口；与 03 §1.4 的 0px 口径差异见 §2。
4. **jsdom 无布局**：拖拽 pointer 路径、`clamp(22vw)` 的视觉效果、玻璃材质/滚动条只能 W5 真机目检；G1 测的是键盘 resize + 记忆写入（真实写回值）。
5. **响应式自动折叠** 在 jsdom 固定 1024 宽下不触发；靠纯函数 `shouldAutoCollapseDocks/clampDockWidth` 与 StrictMode/手写快照测试覆盖逻辑，浏览器行为留 W5。
6. **Mock 徽标只在 AppBar**（视口内 MOCK 水印是 03 §6.2 #7 的要求，归 G3 视口重写）；旧 `MockDataBadge` 未改。
7. **状态栏不可点**（03 §6.1 的点击行为：诊断弹层/单位菜单/复制坐标等归 G5/G6/诊断中心）；G1 只提供可读展示与语义标签。
8. **全仓校验快照含并行 WP 噪声**（截至交付：单测 1 条失败在 G4 `features/timeline`；全仓 tsc 3 条错误在 G6 `features/delivery`，均为六态扩展后的接线中）。G1 作用域始终 `tsc` 0 错、测试全绿；见 `logs/tsc.log`、`logs/vitest-full.log`。
9. **不存在真实延迟/坐标/边选择数据**，因此对应位置固定显式未知；未新增任何伪造数字。
10. **状态栏选择区边数显示 `—` 而非 `0`**：计划 §4 线框写「选择 0面 0边」，但 `cadStore` 只有 `selectedFaceIds`（整数面选择集），没有边缘选择通道；按「未知优先于编造」显示 `0面 —边` 并标 `data-edges-known=false`，待 G3 拾取接线后改为真实计数。
11. **菜单一次性展开多类**：菜单打开时 ←/→ 由 G0 菜单内部消费（菜单项导航），不切分类；分类切换仅在菜单条本身聚焦时生效（符合桌面菜单惯例，已在代码注释说明）。

---

## 10. 给 Lead 的集成说明

1. **App 入口**：`main.tsx` 已由 G0 包好 `AppProviders`。G2 完成后在 `main.tsx` 传入总线：
   ```tsx
   <AppProviders><App commandBus={commandRegistryBus} /></AppProviders>
   ```
   `AppProps.commandBus?: CommandBus` 已冻结（`layout/commandBus.ts`）：`run(id)` + 可选 `canRun(id)→{enabled,disabledReason}` + 可选 `subscribe(listener)`。
2. **视口替换（G3）**：`layout/AppShell.tsx` 里只有一行
   `import { Viewport3D } from "../components/Viewport3D";`
   替换为 G3 的新视口即可；`<main data-testid="viewport-region">` 与 min 480×320 约束保持不动。**注意**：`layout/AppShell.test.tsx` 与 `src/App.test.tsx` 目前 mock 的是旧路径 `../components/Viewport3D`，替换后需同步改 mock 路径（2 处，一行一处）。
3. **面板接入（G4/G5）**：只调用 `registerPanel(slot, {id,title,titleKey?,icon?,component,order?})`，返回 unregister 于 cleanup 调用；不要在外壳里加第二层标题行（§1.5 一区一标题；单面板时面板体裸渲染，多面板自动 Tabs）。`resetPanelRegistry()` 仅供测试。
4. **命令层（G2）**：采用 §8.1 的 command id；`commandBus.canRun` 缺省返回 enabled 即可（外壳在无 canRun 时按可用处理，canRun 抛错会降级为禁用+原因，不会白屏）。
5. **主题/密度**：主题走 G0 `ThemeProvider`（`aether.theme`），密度走 `uiStore`（`aether.ui.layout.density` + `<html data-density>`）；G1 的 AppBar More 菜单已提供两者切换入口，后续 WP 请勿重复造入口。
6. **i18n 解冻**：把 `layout/shellStrings.ts` 的 82 个 key 迁入 `src/i18n/{zh-CN,en}.ts` 并删除该文件；G1 组件是唯一消费点（grep `useShellText`）。
7. **打包**：本 WP 未改 dist/清单/cargo；按 U2→U3→U4→U5 重建即可（temp 构建已验证可产出）。G-4 截图时请重点看：三档宽度下 dock clamp/自动折叠、两主题下 `data-density` 效果、菜单/命令区 26/44 的高度对齐。
8. **测试口径**：`App.test.tsx` 的旧断言改写已逐条登记于 §6.1；若后续需要改回文案断言，请保留 `data-testid`/`data-status` 作为主判据。

---

## 附：证据日志索引

- `logs/tsc-g1-scope.log` — G1 作用域 0 error（exit 0）
- `logs/tsc.log` — 全仓快照（3 error，均在 G6 `features/delivery`，逐条列出；G1 作用域 0）
- `logs/vitest-g1.log` — 4 files / 38 tests 全绿
- `logs/vitest-full.log` — 全仓快照（47 files/365 tests，外部 WP 1 条失败逐条列出）
- `logs/vite-build.log` — 仓库外生产构建（4.85s）
- `logs/quality-greps.log` — 白名单/离线/硬编码/诚实性字符串/testid 清单
