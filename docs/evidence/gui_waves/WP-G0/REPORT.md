# WP-G0 · 设计系统基础层 — 交付报告

| 项 | 值 |
|---|---|
| 工作包 | WP-G0（Phase 17 GUI 深度重构 · W1） |
| 状态 | **完成**（`tsc --noEmit` 0 错；`vitest run` 125/125 绿，其中原有 58 条全绿） |
| 日期 | 2026-12-08 |
| 基线 | `master@7a9e579`（本 WP 未 commit） |
| 写域 | `apps/workbench-ui/src/{styles,design,components/primitives,i18n}/**`、`src/main.tsx`、`src/index.css`、`tailwind.config.js`、`index.html`、`docs/evidence/gui_waves/WP-G0/**` |
| 依据 | `docs/GUI_OVERHAUL_PLAN.md` §2/§3/§4/§5/§7；`docs/evidence/gui_research/02_macos_design_language.md`；`01_current_ui_audit.md` §5.1/§5.3；`03_industrial_cad_ux_patterns.md` §1.4/§6 |
| 规模 | 新增/改写源文件 46 个 · 非测试源码 **6,830 行** · 测试 1,265 行 / 67 条 · 设计 token **131 个**（CSS 唯一真源） |

---

## 0. 摘要（给 Lead 的 6 行）

1. **唯一设计真源已建立**：`src/styles/tokens.css`（131 个 CSS 变量，light/dark + 系统首帧回退 + 低质量降级档）→ `tailwind.config.js` 只做别名（保留默认调色板，旧 `App.tsx` 的 slate/emerald 类不失效）→ `src/design/tokens.ts` 给 three.js / 画布 / 布局数学提供同源 TS 镜像。
2. **29 个通用控件**全部受控、键盘可达、四态齐备、`focus-visible` 统一、图标只用 `lucide-react`（`strokeWidth 1.5` + `absoluteStrokeWidth`）。含 `Menu/MenuItem`（计划 §5 G0 列出的项）。
3. **跨包接口冻结**在 `src/design/contracts.ts`（`PanelSlot`/`ThemeMode`/`Density`/`StatusKind` 四态/`CommandDescriptor`/`ToastKind`/`NumberFormatSpec`/`Locale`），后续 WP 只允许 import，不允许改。
4. **i18n 骨架**：zh-CN 默认 191 词条 + en 全量镜像（漏译是编译错误）+ 16 条术语表；缺 key → 英文回退 + DEV `console.warn`，永不抛错；语言持久化并把 `<html lang>` 同步。
5. **全局壳**：`AppProviders` = ErrorBoundary（白屏兜底 ErrorState + 重试）+ ThemeProvider（data-theme/class/color-scheme）+ ToastProvider + i18n init；`main.tsx` 包住 **未改动的** `App.tsx`。
6. **本轮不动构建产物**：未重建 `dist`、未改 `prebuilt.integrity.sha256`、未跑 cargo；为验证 CSS 管线，`vite build` 输出到仓库外临时目录（日志见 `logs/vite-build.log`），并断言 0 外链、0 `@font-face`、C5 字样与 `id="root"` 保留。

---

## 1. 交付物清单

### 1.1 样式 / 配置（修改 4 + 新增 3）

| 文件 | 行数 | 用途 |
|---|---:|---|
| `apps/workbench-ui/src/styles/tokens.css` | 334 | **唯一设计真源**：语义色、系统状态色、字体栈、8 档字号+行高+字距、间距、圆角+concentric、材质、阴影三档、hairline、动效三档、控件/行/栏高、图标尺寸、`--blur-budget-*`；`[data-theme]` 双主题 + `prefers-color-scheme` 首帧回退 + `[data-quality]` 降级 |
| `apps/workbench-ui/src/styles/base.css` | 225 | `@layer base`：字体栈、`html,body,#root` 全高、`::selection`、细滚动条、统一 `:focus-visible` 焦点环、`prefers-reduced-motion` + `[data-reduced-motion]`、`[data-interacting="true"]` 关模糊、动画 keyframes |
| `apps/workbench-ui/src/styles/tailwind.css` | 136 | 导入 tokens/base + `@tailwind` 指令；`@layer components` 材质类（`mat-chrome/thin/regular/thick/popover/scrim`）、hairline、进场动画；`@layer utilities`（`rounded-concentric`/`tnum`/`scroll-under-chrome`/`truncate-line`/`hit-area`） |
| `apps/workbench-ui/src/index.css` | 11 | 仅 `@import "./styles/tailwind.css"`（纯再导出，避免双入口） |
| `apps/workbench-ui/tailwind.config.js` | 277 | §3.8 `theme.extend` 别名：语义色映射 CSS 变量、fontFamily、fontSize（含字距/字重）、spacing、borderRadius、boxShadow、backdropBlur/Saturate、transitionTimingFunction/Duration、height/width/minHeight/zIndex；**`theme.extend` 保留默认调色板**；`darkMode:"class"`；`future.hoverOnlyWhenSupported` |
| `apps/workbench-ui/index.html` | 12 | `lang="zh-CN"`（默认语言）；保留 `AETHER-CAD Industrial Workbench` 标题子串与 `id="root"`；移除旧 `class="dark"` 与 body 上硬编码 slate 类（否则浅色主题永远被旧类覆盖）；**0 外链** |
| `apps/workbench-ui/src/main.tsx` | 13 | `AppProviders` 包住未改动的 `App`（StrictMode 保留） |

### 1.2 设计 token / 主题 / 冻结契约（新增 3）

| 文件 | 行数 | 用途 |
|---|---:|---|
| `apps/workbench-ui/src/design/tokens.ts` | 406 | CSS token 的 TS 镜像：双主题 `palette`（语义色+11 状态色）、spacing/fontSize/radius/control/icon/duration/easing/blur(+预算)/shadow/zIndex、`cssVars` 名称表、`cssVar()`、`hexToThreeColor()`、`viewportColors()` |
| `apps/workbench-ui/src/design/contracts.ts` | 255 | **跨包冻结接口**：`ThemeMode`/`ResolvedTheme`/`Density`/`StatusKind`+`STATUS_KINDS`+`STATUS_LABEL_KEYS`/`ToastKind`/`PanelSlotId`/`PanelSlot`/`CommandCategory`/`CommandDescriptor`/`NumberFormatSpec`/`NumberFormatter`/`Locale` + 冻结常量表 |
| `apps/workbench-ui/src/design/theme.tsx` | 187 | `ThemeProvider` + `useTheme()`：light/dark/system、localStorage 记忆、`data-theme`/`data-theme-mode`/`class="dark"`/`color-scheme`、系统主题实时跟随、首帧同步应用（无闪白） |

### 1.3 i18n（新增 4）

| 文件 | 行数 | 用途 |
|---|---:|---|
| `apps/workbench-ui/src/i18n/index.ts` | 173 | `t(key, vars)` / `interpolate` / `setLocale` / `getLocale` / `subscribeLocale` / `initI18n` / `useLocale` / `useT`；缺 key 回退英文 + DEV warn；`<html lang>` 同步；localStorage `aether.locale` |
| `apps/workbench-ui/src/i18n/zh-CN.ts` | 236 | 默认语言 191 词条（菜单/视图/建模/检查/交付/状态/单位/错误/a11y/面板/表格）；`MessageKey` 由此推导 |
| `apps/workbench-ui/src/i18n/en.ts` | 226 | en 全量镜像（`Record<MessageKey,string>` ⇒ 漏译 = 编译错） |
| `apps/workbench-ui/src/i18n/glossary.ts` | 170 | 16 条双语术语（布尔/抽壳/圆角/倒角/水密/降级/拒绝/未知/PMI/HLR/B-Rep/网格化/公差/质量属性/特征树/活动句柄）+ `glossaryText()` |

### 1.4 全局壳（新增 1）

| 文件 | 行数 | 用途 |
|---|---:|---|
| `apps/workbench-ui/src/components/AppProviders.tsx` | 100 | `ErrorBoundary`（`getDerivedStateFromError` + ErrorState + 重试/自定义 fallback/onError 钩子）、`ThemeProvider`、`ToastProvider`、`initI18n()` 挂载 |

### 1.5 通用控件库 `src/components/primitives/`（31 个模块，28 个 UI + 3 个基础设施）

| 文件 | 行数 | 用途 |
|---|---:|---|
| `index.ts` | 122 | 唯一 import 入口（组件 + 类型 + 格式化函数 + 冻结 contract 再导出） |
| `cn.ts` | 15 | className 合并（零依赖） |
| `format.ts` | 136 | `NumberFormatSpec` 的**格式化入口**：`formatNumber`/`parseNumericInput`/`stepNumber`/`clampNumber`/`roundToPrecision`/`quantizeToStep`/`resolveNumberFormatSpec` |
| `Icon.tsx` | 61 | lucide 统一封装：size token 16/20/24、`strokeWidth 1.5`、`absoluteStrokeWidth`、无 label 时 `aria-hidden` |
| `Kbd.tsx` | 42 | 快捷键键帽（支持单串或分键） |
| `Button.tsx` | 108 | primary/secondary/ghost/destructive × sm/md/icon；loading 不跳布局 |
| `IconButton.tsx` | 84 | `label` 必填（编译期强制 `aria-label`），22/24/32，命中区 ≥28 |
| `ToggleButton.tsx` | 68 | `aria-pressed` + `data-state`，选中态三重编码 |
| `SegmentedControl.tsx` | 140 | radiogroup + roving tabindex + ←/→/Home/End |
| `Menu.tsx` | 266 | `Menu`+`MenuItem`：role=menu/menuitem(radio)、↑↓/Home/End/Enter/Esc、右侧勾选、`Kbd` 快捷键、禁用原因 |
| `Panel.tsx` | 135 | **唯一标题行**（图标+标题+右侧动作+折叠），`aria-labelledby`，材质可选 |
| `SplitPane.tsx` | 324 | `SplitPane`/`ResizablePanel`/`ResizeHandle`：拖拽 + 键盘 ±10px（Shift 减半）+ Home/End + 双击复位；`role="separator"` + aria-value*；尺寸由外部记忆 |
| `Tabs.tsx` | 173 | tablist/tab/tabpanel、roving tabindex、←/→/Home/End、`idBase` 对齐 aria-controls |
| `Field.tsx` | 88 | label/hint/error + id 关联助手 `describedBy()` |
| `NumberInput.tsx` | 333 | 单位后缀、± stepper、label 拖拽 scrub、`inputMode=decimal`、↑↓（Shift×10 / Alt×0.1）、Enter 提交 / Esc 还原、clamp、`role=spinbutton` + aria-value* |
| `SliderField.tsx` | 141 | 原生 range + 格式化 `<output>` + `aria-valuetext`（"12.50 mm"） |
| `Select.tsx` | 307 | 自绘 popup：combobox/listbox、↑↓/Home/End/Enter/Esc/Tab、点外关闭、`aria-activedescendant` |
| `Checkbox.tsx` | 75 | 原生 checkbox（accent-color 跟随主题）+ indeterminate |
| `Tooltip.tsx` | 148 | 400ms 延迟、`aria-describedby` 指向 tooltip、`aria-keyshortcuts`、Esc/按下即隐、disabled 不显示 |
| `Popover.tsx` | 128 | 锚点渲染函数、点外/Esc 关闭、关闭回焦、placement 四向 |
| `Dialog.tsx` | 207 | modal / 右侧 sheet；portal、`aria-modal` + `aria-labelledby`、焦点移入/循环/还原、Esc、遮罩点击 |
| `ConfirmDialog.tsx` | 73 | 取消/确认（destructive 变体）、busy |
| `Badge.tsx` | 59 | 6 种语义色 chip |
| `StatusPill.tsx` | 85 | 四态 live/degraded/refused/unknown + **三重编码**（色/形/文），`text` 必填，`data-status` |
| `Spinner.tsx` | 37 | `role=status` + 可访问名 |
| `Skeleton.tsx` | 64 | Skeleton + SkeletonText（aria-hidden） |
| `EmptyState.tsx` | 48 | 空态：图标+标题+解释+动作 |
| `ErrorState.tsx` | 85 | `role=alert` + 技术详情 + 重试/额外动作 |
| `Toast.tsx` | 224 | `ToastProvider` + `ToastViewport` + `useToast`：堆叠（默认 3）、自动消失、hover 暂停、action、error=assertive |
| `Table.tsx` | 197 | `<table>`+`scope=col`、可排序表头（button + `aria-sort`）、右对齐数字列、键盘选行、空态、sticky 表头 |
| `VirtualList.tsx` | 96 | 固定行高窗口化 + `aria-setsize/posinset` + 显式 `height`（jsdom 可测） |

### 1.6 测试与证据

| 文件 | 行数 | 内容 |
|---|---:|---|
| `primitives/*.test.tsx`（14 个） | 1,265 | 新增 67 条测试（见 §6） |
| `docs/evidence/gui_waves/WP-G0/logs/tsc.log` | — | `tsc --noEmit` 完整输出 + 退出码 + 耗时 |
| `.../logs/vitest.log` | — | `vitest run` 完整输出 + 退出码 + 耗时 |
| `.../logs/vite-build.log` | — | 仓库外临时目录生产构建完整输出 |
| `.../logs/offline-and-tokens.log` | — | 离线断言 + 131 token/基础层规则在产物 CSS 中的存在性 |
| `.../logs/quality-greps.log` | — | 0 硬编码 hex / 0 外链 / 字形图标核查 / dist 与清单未改 / 白名单核对 |

> `docs/evidence/plan_review/*.log` 是本 WP 开始前就已存在的 untracked 文件（非 G0 产出），未触碰。

---

## 2. tokens 映射表（CSS 变量 ↔ TS token ↔ Tailwind class）

### 2.1 主题机制（为什么不是 `light-dark()`）

- `:root` 存 **light**；`:root[data-theme="dark"]` 覆盖为 dark；`@media (prefers-color-scheme: dark) { :root:not([data-theme]) { … } }` 仅作 **JS 首帧前的回退**（与 dark 块逐行镜像，文件内有注释要求同步）。
- `ThemeProvider` 写 `<html data-theme="light|dark" data-theme-mode="light|dark|system">`、`class="dark"`，`color-scheme` 由 token 块声明。
- 不使用 `light-dark()` 的原因：Tailwind 3 的颜色别名写作 `rgb(var(--x) / <alpha-value>)`，需要**空格分隔的 RGB 分量**；`light-dark()` 求值为 `<color>`，无法再参与 `rgb(... / a)` 组合，`/60` 透明度简写会失效（02 报告 §3.8.b 也标注了该二选一）。因此：**颜色分量 token 用三元组**，其余颜色用完整色值。

### 2.2 语义色 / 系统状态色（全部 32 行，一一对应）

> TS 侧统一从 `palette[theme].semantic.*` / `palette[theme].status.*` 读取（供 three.js/画布），变量名从 `cssVars.*` 读取；组件只允许用 Tailwind class。

| 语义角色 | CSS 变量 | TS token | Tailwind class |
|---|---|---|---|
| 窗口底 | `--surface-canvas` | `semantic.canvas` / `cssVars.surfaceCanvas` | `bg-canvas` `text-canvas` `border-canvas` |
| 面板底 | `--surface-1` | `semantic.surface1` | `bg-surface-1` `text-surface-1`（可 `/60`） |
| 内容卡片 | `--surface-2` | `semantic.surface2` | `bg-surface-2` |
| 凹陷区 | `--surface-3` | `semantic.surface3` | `bg-surface-3` |
| 主强调 | `--accent` | `semantic.accent` | `bg-accent` `text-accent` `ring-accent` `accent-accent` |
| 强调前景 | `--accent-fg` | `semantic.accentFg` | `text-accent-fg` |
| 主文字 | `--text-primary` | `semantic.ink1` | `text-ink` |
| 次文字 | `--text-secondary` | `semantic.ink2` | `text-ink-2` |
| 三级/单位 | `--text-tertiary` | `semantic.ink3` | `text-ink-3` |
| 禁用文字 | `--text-quaternary` | `semantic.ink4` | `text-ink-4` |
| 控件常态填充 | `--fill-primary` | `semantic.fill` | `bg-fill` |
| hover 填充 | `--fill-hover` | `semantic.fillHover` | `bg-fill-hover` |
| 按下填充 | `--fill-press` | `semantic.fillPress` | `bg-fill-press` |
| hairline | `--separator` | `semantic.separator` | `border-separator` `bg-separator` `ring-separator` |
| 输入框描边 | `--border-strong` | `semantic.borderStrong` | `border-border-strong` `ring-border-strong` |
| 键盘选中 | `--selection-bg` | `semantic.selection` | `bg-selection` `bg-selection/20` |
| 非活动选中 | `--selection-bg-inactive` | `semantic.selectionInactive` | `bg-selection-inactive` |
| 焦点环 | `--focus-ring` | `semantic.focus` | `outline-focus` `shadow-focus`（+ base 层 `:focus-visible`） |
| 红 destructive | `--sys-red` | `status.red` | `bg-status-red` `text-status-red` `ring-status-red` |
| 橙 警告 | `--sys-orange` | `status.orange` | `bg-status-orange` … |
| 黄 抑制 | `--sys-yellow` | `status.yellow` | `bg-status-yellow` … |
| 绿 通过 | `--sys-green` | `status.green` | `bg-status-green` … |
| mint | `--sys-mint` | `status.mint` | `bg-status-mint` … |
| teal（曲面） | `--sys-teal` | `status.teal` | `bg-status-teal` … |
| cyan（参考几何） | `--sys-cyan` | `status.cyan` | `bg-status-cyan` … |
| indigo（装配） | `--sys-indigo` | `status.indigo` | `bg-status-indigo` … |
| purple（参数） | `--sys-purple` | `status.purple` | `bg-status-purple` … |
| pink（批注） | `--sys-pink` | `status.pink` | `bg-status-pink` … |
| brown（材质） | `--sys-brown` | `status.brown` | `bg-status-brown` … |
| 材质：不透明功能面 | `--mat-chrome-bg` | `semantic.matChrome` | `.mat-chrome` |
| 材质：浮动工具栏 | `--mat-thin-bg` `--mat-thin-saturate` `--blur-thin` | `semantic.matThin` `blur.thin` | `.mat-thin` + `backdrop-blur-thin` |
| 材质：侧栏/浮面板 | `--mat-regular-bg` `--mat-regular-saturate` `--blur-regular` | `semantic.matRegular` `blur.regular` | `.mat-regular` + `backdrop-blur-regular` |
| 材质：菜单/HUD | `--mat-thick-bg` `--mat-thick-saturate` `--blur-thick` | `semantic.matThick` `blur.thick` | `.mat-thick` + `backdrop-blur-thick` |
| 材质：popover/tooltip | `--mat-popover-bg` `--blur-popover` | `semantic.matPopover` `blur.popover` | `.mat-popover` + `backdrop-blur-popover` |
| 材质：遮罩 | `--mat-scrim` | `semantic.matScrim` | `.mat-scrim` |

> 深色值在 `[data-theme="dark"]` 块中同名覆盖；TS `palette.dark` 同步给出。`tailwind.config.js` 用 `rgb(var(--x) / <alpha-value>)` 的语义组：`canvas/surface/accent/status`；用 `var(--x)` 的组：`fill/ink/separator/border/selection/focus`（报告 §3.8 的同一取舍）。

### 2.3 字体与字号阶梯（8 档，唯一允许的 size）

| CSS 变量 | TS token | Tailwind class | 值（size/line/tracking/weight） |
|---|---|---|---|
| `--font-ui` | `fontFamily.ui` | `font-ui` | 系统栈（`-apple-system` 起，`Microsoft YaHei`/`PingFang SC` 收） |
| `--font-mono` | `fontFamily.mono` | `font-mono` | `ui-monospace` → `Cascadia Mono` → `Consolas` |
| `--text-caption2-*` | `fontSize.caption2` | `text-caption2` | 10 / 13 / +0.12 / 400 |
| `--text-caption-*` | `fontSize.caption` | `text-caption` | 11 / 13 / +0.06 / 400 |
| `--text-footnote-*` | `fontSize.footnote` | `text-footnote` | 12 / 16 / 0 / 400 |
| `--text-body-*` | `fontSize.body` | `text-body` | 13 / 16 / −0.08 / 400 |
| `--text-subhead-*` | `fontSize.subhead` | `text-subhead` | 15 / 20 / −0.23 / 500 |
| `--text-title3-*` | `fontSize.title3` | `text-title3` | 17 / 22 / −0.43 / 600 |
| `--text-title2-*` | `fontSize.title2` | `text-title2` | 20 / 25 / −0.45 / 600 |
| `--text-title1-*` | `fontSize.title1` | `text-title1` | 26 / 32 / +0.22 / 400 |

> 与 02 报告原始 12 档的差异：按本 WP 任务书收敛为 **10/11/12/13/15/17/20/26 共 8 档**（02 §8.2 也建议只用 8 档）。行高/字距取 HIG tracking 表对应值；`title2` 的 20pt 行高取 25px（HIG 表给出字距 −0.45，行高按 1.25 倍取整到 25）。

### 2.4 间距 / 圆角 / 控件与图标

| 组 | CSS 变量 | TS token | Tailwind |
|---|---|---|---|
| 间距 4px 网格 | `--space-0 … --space-12`（0/2/4/6/8/12/16/20/24/32/40/48/64） | `space[0..12]` | `p-*` `m-*` `gap-*` `px-*`（覆盖默认 spacing） |
| 控件圆角 | `--radius-control`(6) | `radius.control` | `rounded-control` |
| 紧凑圆角 | `--radius-control-sm`(5) | `radius.controlSm` | `rounded-control-sm` |
| 大控件圆角 | `--radius-control-lg`(8) | `radius.controlLg` | `rounded-control-lg` |
| chip | `--radius-chip`(6) | `radius.chip` | `rounded-chip` |
| 菜单 | `--radius-menu`(10) | `radius.menu` | `rounded-menu` |
| 面板/卡片 | `--radius-panel`/`--radius-card`(12) | `radius.panel`/`radius.card` | `rounded-panel` `rounded-card` |
| sheet | `--radius-sheet`(16) | `radius.sheet` | `rounded-sheet` |
| 窗口 | `--radius-window`(26) | `radius.window` | `rounded-window` |
| 圆形 | `--radius-full` | `radius.full` | `rounded-full` |
| concentric 间距 | `--radius-concentric-gap`(8) | `radius.concentricGap` + `concentricRadius()` | `rounded-concentric`（`r_inner = max(5, r_outer − gap)`） |
| 控件高 | `--control-xs/sm/md/lg` = 20/22/24/32 | `control.xs/sm/md/lg` | `h-control-xs` `h-control-sm` `h-control` `h-control-lg` `w-control*` |
| 命中区 | `--hit-min`(28) | `control.hitMin` | `min-h-hit` `min-w-hit` + `.hit-area::after` |
| 行高 | `--row-compact/regular/comfortable`=22/24/28 | `control.rowCompact/row/rowComfortable` | `h-row-compact` `h-row` `h-row-comfortable` |
| 栏高 | `--bar-toolbar(-compact)`=40/36、`--bar-status`=22、`--tab-height`=28 | `control.barToolbar…` | `h-toolbar` `h-toolbar-compact` `h-status` `h-tab` |
| 图标 | `--icon-16/20/24`、`--icon-stroke`=1.5 | `icon.sm/md/lg`、`icon.strokeWidth` | `<Icon size={16|20|24}>`（不走 class，尺寸由组件 token 常量控制） |
| 阴影 | `--shadow-control` `--shadow-popover` `--shadow-panel` `--shadow-inner-highlight` | `shadow.control/popover/panel/highlight` | `shadow-control` `shadow-popover` `shadow-panel` `shadow-highlight` |
| 模糊预算 | `--blur-budget-max-faces`=3、`--blur-budget-max-radius`=24px、`--blur-budget-max-area-ratio`=0.25 | `blur.budget.maxFaces/maxRadius/maxAreaRatio` | 仅断言用（CSS 变量 + TS 常量） |
| 层级 | `--z-base/chrome/popover/modal/toast/tooltip` | `zIndex.*` | `z-base` `z-chrome` `z-popover` `z-modal` `z-toast` `z-tooltip` |

### 2.5 动效（三档 + Apple 曲线）

| CSS 变量 | TS token | Tailwind |
|---|---|---|
| `--dur-instant/fast/base/slow/exit` = 0/100/150/200/100ms | `duration.*` | `duration-instant` `duration-fast` `duration-base` `duration-slow` `duration-exit` |
| `--ease-out-apple` = `cubic-bezier(0.25,1,0.5,1)` | `easing.outApple` | `ease-out-apple` |
| `--ease-in-apple` = `cubic-bezier(0.4,0,1,1)` | `easing.inApple` | `ease-in-apple` |
| `--ease-io-apple` = **`cubic-bezier(0.32,0.72,0,1)`** | `easing.ioApple` | `ease-io-apple` |
| `--ease-snappy` = `cubic-bezier(0.34,1.28,0.64,1)` | `easing.snappy` | `ease-snappy` |

> 动效纪律：只动 `background-color/opacity/transform`；**动画期间绝不改 `backdrop-filter` 半径**（§5.3：Chrome 每个新半径编译新 shader）；`prefers-reduced-motion` 下位移类动画直接取消。

### 2.6 纪律与核验

- **组件里 0 个硬编码 hex**（`logs/quality-greps.log` §1 计数 0；唯一允许的 hex 在 `design/tokens.ts`）。
- `tokens.css` 中 131 个唯一 token、182 处声明（双主题 + 首帧回退镜像）。
- 构建产物中 131 个 token 组与基础层规则全部存在（`logs/offline-and-tokens.log` §3/§4）。
- `rounded-concentric` 等未使用的 `@layer utilities` 会被 Tailwind tree-shake（标准行为），首个使用它的 WP 编译时自动生成。

---

## 3. 组件 API 与状态矩阵

### 3.1 统一交互状态（所有控件共用，来自 base 层 + token）

| 状态 | 实现 | 说明 |
|---|---|---|
| normal | `bg-fill` / 透明 / `bg-surface-2` | 按语义层选择 |
| hover | `hover:bg-fill-hover` | `hoverOnlyWhenSupported: true` ⇒ 只在 `@media (hover:hover)` 生效，触屏无残留 |
| active/pressed | `active:bg-fill-press`（Button 变体为 `bg-accent/80` 等） | 按下立即有反馈 |
| selected/pressed | `aria-pressed`/`aria-selected` + 背景/文字/图标三重变化 | Segmented/Toggle/Tab/Menu radio |
| disabled | `disabled:opacity-40` + `pointer-events-none`（`aria-disabled` 同步） | 不做"灰色实心"，且 Menu/命令类必须给 `disabledReason`/`title` |
| focus-visible | base 层 `:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 1px }` | 只在键盘触发，统一颜色/宽度 |
| loading | Button/IconButton：内容换 `Spinner` + `aria-busy` + 保持盒尺寸 | 不跳布局 |

### 3.2 组件 API / 状态 / a11y 一览

| 组件 | 关键 props | 状态 | a11y / 键盘 |
|---|---|---|---|
| `Icon` | `icon,size(16/20/24),strokeWidth,label?` | — | 无 `label` ⇒ `aria-hidden`；有 ⇒ `role="img" aria-label` |
| `Kbd` | `keys:string\|string[]` | — | `<kbd>`，语义快捷键另由 `aria-keyshortcuts` 承载 |
| `Button` | `variant,size(sm/md/icon),icon,iconPosition,loading,disabled` | 4 态 + loading | 原生 button + `aria-busy`；`size="icon"` 无名称时 DEV 警告 |
| `IconButton` | `label*（必填）,icon,variant,size(sm/md/lg),loading` | 4 态 + loading | `label` ⇒ `aria-label`/`title`；命中区 ≥28 |
| `ToggleButton` | `pressed*,onPressedChange*,label,icon,iconOnly` | on/off/disabled | `aria-pressed` + `data-state`；Space/Enter 原生 |
| `SegmentedControl` | `options,value,onChange,ariaLabel*,size,fullWidth,disabled` | selected/hover/disabled | `radiogroup`+`radio`，roving tabindex，←→↑↓/Home/End |
| `Menu` | `items[],open,onOpenChange,trigger(props),ariaLabel*` | open/active/disabled/danger/checked | `menu`/`menuitem(radio)`，↑↓/Home/End/Enter/Esc/Tab，Esc 回焦触发器，禁用带原因 |
| `Panel` | `title*,icon,actions,children,footer,material,padded,collapsible,collapsed,onCollapsedChange` | expanded/collapsed | `section[aria-labelledby]`，唯一 `h2`；折叠按钮 `aria-expanded/aria-controls` |
| `SplitPane` | `orientation,size*,min,max,onResize,onResizeEnd,defaultSize,secondaryFirst,primary,secondary,ariaLabel` | dragging/idle/disabled | `role="separator"` + `aria-orientation/valuenow/min/max`；←→/↑↓ ±10（Shift 5）/Home/End/双击复位 |
| `ResizablePanel` | `side,size,min,max,onResize,children` | 同上 | 同上（内置 `ResizeHandle`） |
| `Tabs`/`TabPanel` | `items,value,onChange,ariaLabel,idBase` / `id,activeId,idBase` | selected/disabled | `tablist/tab/tabpanel`，roving tabindex，←→/Home/End |
| `Field` | `label*,htmlFor,hint,error,hintId,errorId,required,children` | hint / error | `<label htmlFor>`；error `role="alert"`；`describedBy()` 助手 |
| `NumberInput` | `value*,onChange*,onCommit,min,max,step,precision,unit,label,ariaLabel,hint,error,stepper,scrub,disabled,readOnly,size` | focus/idle/invalid/clamped/disabled/scrubbing | `role="spinbutton"` + `aria-valuenow/min/max/valuetext`；↑↓（Shift×10/Alt×0.1）、Enter 提交、Esc 还原；`inputMode=decimal` |
| `SliderField` | `value*,onChange*,min*,max*,step,label,ariaLabel,unit,precision,hint,error,showValue` | focus/disabled | 原生 range + `aria-valuenow/min/max/valuetext` + `<output>` |
| `Select` | `value*,options*,onChange*,label,ariaLabel,hint,error,size,placeholder` | closed/open/active/disabled | `combobox`+`listbox`+`option`，↑↓/Home/End/Enter/Space/Esc/Tab，`aria-activedescendant`，点外关闭 |
| `Checkbox` | `checked*,onCheckedChange*,label*,description,indeterminate,disabled` | checked/unchecked/mixed | 原生 checkbox；整行 label 可点；`aria-describedby` |
| `Tooltip` | `content*,shortcut,children(单元素)*,delayMs=400,placement,disabled` | hidden/visible | `role="tooltip"` + `aria-describedby`（始终指向节点）+ `aria-keyshortcuts`；Esc/按下即隐；`hidden` 属性切换 |
| `Popover` | `open*,onOpenChange*,trigger(props)*,children,ariaLabel*,placement` | closed/open | `role="dialog" aria-modal="false"`，Esc/点外关闭，关闭回焦 |
| `Dialog` | `open*,onClose*,title*,description,children,footer,variant(modal\|sheet),size,closeOnBackdrop,hideCloseButton` | closed/open | portal + `role="dialog" aria-modal aria-labelledby`；焦点移入/循环/还原；Esc；遮罩点击可关 |
| `ConfirmDialog` | `open*,title*,description,confirmLabel,cancelLabel,tone,onConfirm*,onCancel*,busy` | idle/busy | 复用 Dialog；destructive 用红变体 |
| `Badge` | `children,variant,icon,size,title` | — | 纯展示，`data-variant` |
| `StatusPill` | `status*,text*（必填）,detail?,compact` | live/degraded/refused/unknown | `role="status"` + `data-status`；**色/形/文三重编码**；无障碍名 = 状态词 + 文本 + detail |
| `Spinner` | `size,label` | — | `role="status" aria-live="polite" aria-label` |
| `Skeleton`/`SkeletonText` | `width,height,radius,lines,gap` | — | `aria-hidden`（交给邻近 Spinner/阅读区播报） |
| `EmptyState` | `title*,description,icon,actions,compact` | — | 文案+动作；`data-testid=empty-state` |
| `ErrorState` | `title,description,details,tone,onRetry,retryLabel,actions` | error/warning | `role="alert"` + 技术详情 `<pre>` |
| `Toast` | `ToastProvider(defaultDurationMs,maxVisible)` + `useToast().toast({kind,title,description,durationMs,action})` | queued/visible/paused/dismissed | 区域 `role="region" aria-live=polite`；error 条目 `role="alert"`；hover/focus 暂停；手动关闭 |
| `Table` | `columns[],rows[],getRowId,ariaLabel,sort,onSortChange,selectedRowId,onRowSelect,emptyState,maxHeight,rowHeight` | default/sorted-hover/selected/disabled/empty | `<table>`+`th scope=col`+`aria-sort`（表头内 button）；行 `tabIndex=0` + Enter/Space 选择 |
| `VirtualList` | `items,rowHeight,height*,renderRow,getKey,overscan,ariaLabel,emptyState,onRangeChange` | windowed/empty | `role=list` + `listitem` + `aria-setsize/posinset`；固定行高窗口化 |

> 全部组件 props 显式类型（无 `any`、无 `React.FC` 泛型擦除）；`strict: true` 下通过。

### 3.3 图标纪律

- 只用 `lucide-react`；一律经 `Icon` 封装（`size` token + `strokeWidth 1.5` + `absoluteStrokeWidth`）。
- 已核查：组件 JSX 中 **0 个字符符号当图标**（`logs/quality-greps.log` §4；剩余 3 处是文本占位符 `—`，非图标）。
- `Select` 的勾选在右侧（macOS 惯例），使用 `Check` 图标；stepper 用 `Minus/Plus`；不显示原生 number spinner。

---

## 4. 跨包接口冻结说明（`src/design/contracts.ts`）

**冻结规则**：G1–G6 只能 `import type`（或 import 冻结常量表）使用以下定义；**不得在本文件之外重新声明同名类型，不得修改字段名/语义/可选性**。需要扩展时由 Lead 改本文件一次，并在本报告记录变更。

| 类型 / 常量 | 语义与字段 |
|---|---|
| `ThemeMode` | `"light" \| "dark" \| "system"` — 用户偏好；`system` 跟随系统 |
| `ResolvedTheme` | `"light" \| "dark"` — 实际绘制主题（写 `data-theme`） |
| `THEME_MODES` | 冻结顺序 `[light, dark, system]`（设置菜单/测试遍历） |
| `Density` | `"compact" \| "regular"` — CAD 默认 compact（行 22 / 控件 22）；**不改变字号** |
| `DENSITIES` | `[compact, regular]` |
| `StatusKind` | **四态**：`live` 全达成 / `degraded` 达成但降级（必须带 fallback 值）/ `refused` 明确拒绝（必须带原因+"未修改模型"）/ `unknown` 未结算（灰，禁止当绿） |
| `STATUS_KINDS` | 固定顺序 `[live, degraded, refused, unknown]` |
| `STATUS_LABEL_KEYS` | 四态 → i18n label key（`status.live` …），供 `StatusPill` aria-label 用 |
| `ToastKind` | `info \| success \| warning \| error`；error 用 assertive 播报；warning 用于"部分成功"而不是 refused |
| `TOAST_KINDS` | 冻结顺序 |
| `PanelSlotId` | `"left" \| "right" \| "bottom"` — 壳层 dock 区域 |
| `PANEL_SLOT_IDS` | `[left, right, bottom]` |
| `PanelSlot` | 面板注册描述符（**只描述，不 import feature**）：`id`（稳定注册键）、`titleKey`（i18n key）、`icon?`（lucide 名字，由壳层 registry 解析）、`slot`、`order`（同区升序）、`defaultSizePx/minSizePx/maxSizePx`（px，壳层 clamp）、`collapsible/defaultCollapsed`、`persistKey`（壳层 localStorage 后缀；**primitive 自己不持久化**）、`render?(): ReactNode`（由功能 WP 注入） |
| `CommandCategory` | `file/edit/view/model/inspect/deliver/help` |
| `COMMAND_CATEGORIES` | 冻结顺序（菜单条顺序） |
| `CommandExecute` | `() => void \| Promise<void>` — 执行体；错误上报由调用方负责 |
| `CommandDescriptor` | 菜单条 / 命令区 / ⌘K / 右键菜单 / 快捷键 **共用**的命令描述：`id`、`titleKey`、`category`、`keywords?`（搜索别名/DSL 动词）、`defaultKeys?`（归一化键位，如 `"Mod+K"`）、`icon?`、`enabled?`、`disabledReasonKey?`（**enabled=false 时必填**，诚实性要求）、`dangerous?`、`hidden?`、`execute?` |
| `NumberFormatSpec` | 数值展示规格：`unit?`、`precision?`、`min?/max?`（展示域，null=无界）、`step?`、`factor?`（`display=value*factor`）、`trimTrailingZeros?`、`spaceBeforeUnit?`、`showSign?` |
| `NumberFormatter` | `(value, spec?) => string`；实现唯一入口：`primitives/format.ts#formatNumber` |
| `DEFAULT_NUMBER_FORMAT_SPEC` | `{unit:"mm", precision:2, step:0.1, factor:1, spaceBeforeUnit:true, …}` |
| `Locale` | `"zh-CN" \| "en"`；i18n 模块只从此处 import（禁止二次定义） |
| `LOCALES` / `DEFAULT_LOCALE` / `FALLBACK_LOCALE` | `[zh-CN, en]` / `zh-CN` / `en` |

---

## 5. i18n 词条规模与缺 key 策略

- **规模**：`zh-CN` **191 条**、`en` **191 条**（类型上强制全量镜像）；`glossary.ts` **16 条**术语（zh/en 双解）。
- **分组**：`common`(44) / `menu`(23) / `view`(17) / `model`(16) / `inspect`(11) / `deliver`(11) / `status`(12) / `unit`(10) / `error`(13) / `a11y`(25) / `panel`(6) / `misc`(6)。覆盖任务要求的"菜单/视图/建模/检查/交付/状态/错误/单位"。
- **`t(key, vars?)`**：`{name}` 占位符替换；未知占位符原样保留。
- **解析顺序**：当前语言 → `en` 回退 → key 本身。
  - 命中回退：`import.meta.env.DEV` 下 `console.warn('[i18n] missing "x" in "zh-CN", using "en"')`；
  - 全部缺失：DEV warn，返回 key；**任何情况都不抛错**（生产静默）。
- **持久化**：`localStorage["aether.locale"]`（读写全部 try/catch，隐私模式降级为会话内生效）。
- **`<html lang>`**：`initI18n()` / `setLocale()` 同步写入；`index.html` 出厂即 `lang="zh-CN"`。
- **React 接入**：`useLocale()`（`useSyncExternalStore`，零新依赖）、`useT()`；切换语言自动重渲染（有测试）。
- **术语表**：`glossaryText(key, locale)` 返回 `{term, definition}`（未知 key 返回 `null`，调用方决定是否渲染），供 `Tooltip`/帮助面板使用；i18n 提供 `glossary.tooltip = "{term}：{definition}"` 模板。
- **验证**：`I18n.test.tsx` 覆盖变量替换、默认语言、en 切换与 `lang` 同步、**缺 key 英文回退 + warn**、完全未知 key 不抛错、术语本地化、订阅重渲染。

---

## 6. 测试清单

### 6.1 原有回归网（未删改、未弱化）

| 文件 | 条数 | 结果 |
|---|---:|---|
| `src/App.test.tsx` | 2 | ✅ 全绿（`App.tsx` 未改动） |
| `src/workbench.test.ts` | 56 | ✅ 全绿 |
| **小计** | **58** | **58/58 绿** |

### 6.2 新增测试（14 个文件 / 67 条，全部通过）

| 测试文件 | 条数 | 覆盖点 |
|---|---:|---|
| `Button.test.tsx` | 5 | 变体/尺寸 class、disabled 不触发、loading 的 `aria-busy`+sr-only 标签、**IconButton `aria-label` 强制**、ToggleButton `aria-pressed` |
| `NumberInput.test.tsx` | 8 | spinbutton aria、单位后缀、clamp（99→10、−4→0）、± 按钮、↑↓、Shift ×10、Alt 细步、非法输入 `aria-invalid`+alert、Esc 还原；`formatNumber/parseNumericInput/stepNumber` |
| `StatusPill.test.tsx` | 7 | 四态 `data-status` + 文本 + 无障碍名（`it.each` 4 条）、unknown 非绿色、degraded detail、四态图形不同 |
| `Tooltip.test.tsx` | 2 | `aria-describedby`/`aria-keyshortcuts`、focus 显示/blur 隐藏、disabled 不显示 |
| `Toast.test.tsx` | 3 | 出现/自动消失、error=`role=alert`+action、手动关闭 |
| `Panel.test.tsx` | 3 | 唯一标题行 + `aria-labelledby` + actions、折叠 `aria-expanded`、collapsed 不渲染 body |
| `Theme.test.tsx` | 3 | 写 `data-theme`/`class="dark"`/localStorage、持久化恢复 + toggle、无 Provider 抛错 |
| `I18n.test.tsx` | 6 | 插值、zh→en + `html lang`、**缺 key 英文回退 + warn**、未知 key 不抛、术语、订阅重渲染 |
| `AppProviders.test.tsx` | 3 | **ErrorBoundary 捕获 → ErrorState → 重试恢复**、自定义 fallback、Theme/Toast/i18n 挂载 |
| `VirtualList.test.tsx` | 3 | 1000 条只渲染 9 行窗口、滚动换窗、空态 |
| `Interaction.test.tsx` | 7 | Segmented radiogroup+方向键、Select 键盘开/选/Esc、Tabs tablist/aria-controls/隐藏面板、SplitPane separator 键盘 resize |
| `TableDialog.test.tsx` | 4 | 表头 `aria-sort` + 排序回调、键盘选行 + 空态；Dialog `aria-modal`/Esc/回焦、closed 不渲染 |
| `FormFields.test.tsx` | 10 | Checkbox 受控/indeterminate、Slider `aria-valuetext`、Field hint/error id、Badge variant、EmptyState、ErrorState alert+retry、Skeleton/Spinner a11y、ConfirmDialog 双动作 |
| `Menu.test.tsx` | 3 | menu 打开/焦点/执行、禁用项跳过 + 原因、Esc 回焦 |
| **小计** | **67** | **67/67 绿** |

### 6.3 汇总

- `vitest run`：**16 个文件 / 125 条 / 125 passed**（58 旧 + 67 新），日志 `logs/vitest.log`。
- **没有删除、跳过或弱化任何既有测试**；`App.tsx` 保持原样，旧断言全部通过。
- 断言风格：不依赖 jest-dom（沿用工程既有约定），使用原生属性/角色查询，所有交互控件用 `role` + 可访问名定位。

---

## 7. 实测耗时（本机，node v24.21.0 / Windows 11 / MSYS bash）

| 步骤 | 命令 | 实测 | 结果 |
|---|---|---|---|
| 类型检查 | `node pnpm.mjs --dir apps/workbench-ui exec tsc --noEmit` | **1.87 s**（wall 1871 ms） | 0 错 |
| 单测 | `… exec vitest run` | **4.06 s**（vitest 自报 2.80 s；125 条） | 125/125 |
| 生产构建（仅验证，输出仓库外） | `… exec vite build --outDir "C:\…\Temp\ui-build-g0" --emptyOutDir` | **3.56 s**（vite 自报 2.69 s；1608 modules） | 成功 |
| 产物大小 | `assets/index-*.css` 40,091 B；`assets/index-*.js` 760,354 B | — | 与重构前同量级（单 chunk，符合 C8） |

> 未执行：`cargo build`、`cargo test`、`prebuilt-integrity.sh`、dist 重建（按任务约束留给 Lead 集成时统一做，且本 WP 不改 dist/清单）。

---

## 8. 未覆盖 / 已知限制

1. **未做真实浏览器视觉验收**（1440×900 / 1280×800 / 1024×700 × 双主题截图属 G7）：jsdom 无布局/无 `backdrop-filter`，玻璃材质、concentric 观感、滚动条样式需在 G7 截图阶段目检。
2. **鼠标拖拽路径未自动化**：`SplitPane` 的 pointer 拖拽、`NumberInput` 的 scrub 已实现，但 jsdom 无布局/指针捕获几何；测试只覆盖键盘 resize（`aria-valuenow` 断言）。G1/G5 接线后需在真实浏览器补交互走查。
3. **对比度未自动测量**：颜色取自 HIG 2025 官方 RGB（02 §3.1.1），但本轮无 axe/对比度脚本（G-8 计划在 G7 用 axe-lite）；`ink-3` 只用于非关键信息。
4. **`Tooltip` 用 `cloneElement` 注入 aria/事件**：`children` 必须是单个 React 元素（已用 `isValidElement` 守卫）；由调用方保证可控。
5. **`TabPanel` 需要消费方传同一个 `idBase`** 才能让 `aria-controls` 与 `aria-labelledby` 闭合（`Tabs` 的 `idBase` 与 `TabPanel` 的 `idBase` 必须一致）；未传时 `Tabs` 用内部 `useId`，面板回退到 `tabs-panel-<id>`，a11y 关系会弱化。已在 JSDoc 中写明。
6. **`VirtualList` 要求显式 `height`**（不做 ResizeObserver 测量）：jsdom 与隐藏面板高度为 0，测量会渲染空窗；由 G4 面板把实测高度传入。
7. **`NumberInput` 的 Alt 细步受字段精度约束**：`step=1` 时 Alt 细步（0.1）会被四舍五入回整数；需要细调时字段应给 `step=0.1`。已有测试固定该语义。
8. **`light-dark()` 未采用**（原因见 §2.1）；`prefers-color-scheme` 块与 dark 属性块是**手工镜像**，新增 token 时必须三处同步（文件头已注释）。
9. **未实现 MenuBar/CommandPalette/StatusBar 等业务组件**（G1/G2）；`Menu/MenuItem` 只是菜单**呈现层**，命令注册/执行/快捷键归 G2。
10. **`Rounded-concentric` 等未被使用的 utilities 会被 Tailwind tree-shake**（标准行为）；首个使用它的 WP 构建时自动生成。
11. **未新增任何 npm 依赖 / 未升级 Tailwind / 未引入 UI 框架**；未使用外部字体（系统栈）、未使用 `@font-face`。
12. **`App.tsx` 仍是旧壳**（本轮禁止改）：`main.tsx` 已套上 Provider 与全局 token 样式，但视觉切换要等 G1 重写 App；旧 `slate/emerald` 类之所以保留，是因为 `tailwind.config.js` 只做 `extend`。
13. **i18n 的"缺 key 回退"测试**通过在测试内临时删除 zh-CN 字典键来触发；生产代码没有测试专用 API。
14. **无障碍角色覆盖**：menu/tablist/dialog/combobox/radiogroup/spinbutton/list/table 均实现；未做屏幕阅读器实机走查（G7）。

---

## 9. 复跑命令（逐条可复制）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

# ① 类型检查（期望 0 行输出、exit 0）
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit

# ② 单测（期望 Test Files 16 passed / Tests 125 passed）
node "$PNPM" --dir apps/workbench-ui exec vitest run

# ③ 仅验证构建（输出必须指到仓库外，否则会覆盖 dist —— 本 WP 严禁）
node "$PNPM" --dir apps/workbench-ui exec vite build \
  --outDir "C:\\Users\\<you>\\AppData\\Local\\Temp\\ui-build-g0" --emptyOutDir

# ④ 离线/契约断言（对 ③ 的产物）
grep -c "AETHER-CAD Industrial Workbench" "<out>/index.html"
grep -c 'id="root"' "<out>/index.html"
grep -q "http://\|https://" "<out>/index.html" && echo "FAIL" || echo "OK: no external URL"
grep -c "@font-face" "<out>"/assets/*.css
grep -o -- "--surface-1:[^;]*" "<out>"/assets/*.css

# ⑤ 设计纪律核查
grep -rnE "#[0-9a-fA-F]{3,8}" apps/workbench-ui/src/components | wc -l   # 期望 0
git status --porcelain apps/workbench-ui/dist apps/workbench-ui/prebuilt.integrity.sha256 | wc -l  # 期望 0
```

**下一步（G7/Lead）**：`vite build` 重建 `apps/workbench-ui/dist` → 用 04 §3.2 的 python 脚本重生成 `prebuilt.integrity.sha256` → `cargo build -p aether-app --release` → `cargo test --release -p aether-app --test wp_i5_offline_ui`（8/8）。本 WP 已保证 `index.html` 仍含 C5 字样、`id="root"` 且无外链。

---

## 10. 下游 WP 接入指南（G1–G6 用，避免重复造轮子）

1. **样式**：`src/index.css` 已由 `main.tsx` 引入；新组件只用 Tailwind 语义类（`bg-surface-1`、`text-ink-2`、`h-control`、`rounded-panel`、`shadow-popover`、`text-body`…）。需要 three.js 颜色时 `import { palette, viewportColors, hexToThreeColor } from "../design/tokens"`。
2. **组件**：`import { Button, Panel, NumberInput, StatusPill, Table, VirtualList, … } from "../components/primitives"`；不要直接 import 单文件。
3. **主题**：壳层（G1）用 `useTheme()` 读 `mode/resolved`，写 `setMode`；不要自己碰 `document.documentElement.dataset`。
4. **面板注册**：G1 的 `panelApi.ts` 以 `PanelSlot` 为唯一描述符；尺寸/折叠持久化由壳层负责（primitive 不写 storage）。
5. **命令**：G2 的命令注册表以 `CommandDescriptor` 为唯一形状；`Menu`/后续 ⌘K 都消费它；禁用项必须带 `disabledReasonKey`。
6. **数值**：G5 的参数网格一律 `NumberInput` + `NumberFormatSpec`（`formatNumber`/`parseNumericInput` 从 primitives barrel 导入）；单位显示走 `spec.unit`，不要自己拼字符串。
7. **诚实状态**：G4/G5/G6 一律用 `StatusPill`（`text` 必填）；颜色不是唯一通道，不要用 Badge 冒充状态。
8. **i18n**：所有新文案进 `zh-CN.ts` + `en.ts`（en 类型强制全量）；组件内 `useT()`，非组件模块 `t()`；`<html lang>` 不要手改。
9. **a11y**：图标按钮用 `IconButton`（`label` 编译期必填）；弹层用 `Tooltip`/`Popover`/`Dialog`；不要写 `title` 充当唯一提示。
