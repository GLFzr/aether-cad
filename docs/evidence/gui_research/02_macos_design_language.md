# 02 · macOS 设计语言（Tahoe / Liquid Glass）落地规范

> 调研对象：AETHER-CAD GUI 重构（`apps/workbench-ui`）
> 调研时间：2026-12-08 ｜ 目标风格：最新 macOS（macOS 26 Tahoe → 27 Golden Gate 回归修正）+ 保留 Big Sur 以来的经典 HIG
> 定位：工业 CAD 的密度与信息量，不是消费级 App。
>
> 置信度标记沿用调研惯例：
> **[HIG]** Apple 人机界面指南原文；**[WWDC]** Apple 工程师在 WWDC25/26 session 中所述；
> **[实测]** 第三方实测数据；**[二手]** 经第三方整理引用的 HIG 内容（本次未直接抓取原页）；
> **[本文]** 本报告的工程取舍/自测值，Apple 未公布对应数字，可按需微调。

---

## 0. TL;DR（先看这 8 条）

1. **两层模型是这套语言的地基**：`Liquid Glass` 只能用于「功能层」（工具栏、侧边栏、浮层、菜单），**`content layer` 禁止用玻璃**，内容区用标准材质或不透明底色。CAD 强化的点在于：**inspector 里全是数字，属于 content layer，必须不透明**（这是对 HIG「inspector 用 edge-to-edge glass」的有意偏离，见 §8）。
2. **不要在 Chromium `--app` 窗口里伪造 macOS 红绿灯**。当前 launcher 是 `chrome.exe --app=<url> --window-size=1440,900`，Windows 上它带**真实原生标题栏**，页面里再画一遍 = 双层假窗 + 无拖拽区（`-webkit-app-region` 在 Chromium `--app` 中不存在）。真红绿灯只在 Tauri/Electron 的 `titleBarStyle: overlay` 下才成立。见 §4.1。
3. **accent 用 HIG 2025 统一后的系统蓝**：light `#0088FF` / dark `#0091FF`（不是老的 `#007AFF`/`#0A84FF`）。
4. **正文 13px / 行高 16px / 字距 −0.08px**，这是 macOS 的 `body`；最小 10px（HIG 硬线）。字距表见 §3.2，是这套语言里最容易被忽略、但一眼看真假的细节。
5. **控件高度：紧凑 22 / 常规 24 / 工具栏命中 28 / 大 32**；HIG 的 28×28 是**命中区**不是视觉高度。
6. **圆角是 concentric（同心）关系，不是一堆魔法数字**：`r_inner = r_outer − gap`。窗口 26（带工具栏）/16（仅标题栏），浮层 12，卡片 12，菜单 10，控件 6。
7. **毛玻璃只给 3 个面**：顶部工具栏条、可折叠侧边栏、浮层面板。每个面 `blur ≤ 24px`、可见面积 ≤ 视口 25%，**相机轨道操作期间必须关掉 blur**（3D 视口每帧变化 → 每帧重采样一次高斯模糊，见 §5.3）。
8. **动效只用 100/150/200ms 三档 + 一条 out 曲线**；`prefers-reduced-motion` 下 transform → opacity。

---

## 1. 事实基线（决定取舍的硬约束）

| 事实 | 证据 | 对设计的影响 |
|---|---|---|
| 外壳 = `chrome.exe --app=<url>`，窗口 1440×900 | `crates/aether-app/src/main.rs:48-49` | `--app` 在 Windows 保留**原生标题栏**；页面内伪造 macOS 窗框必然错位 |
| 本机 Chrome **158.0.8127.108** | 实测 `chrome.exe --version` | 现代 Chromium：`color-mix()`、`light-dark()`、`@property`、`linear()` easing、`corner-shape: squircle`、容器查询、`:has()` 全部可用。可直接用 CSS 变量做双主题 |
| `tailwind.config.js` 的 `theme.extend` 为**空** | `apps/workbench-ui/tailwind.config.js` | token 体系是白地起建，无历史包袱，也无兼容债 |
| `src/index.css` 只有 3 条 `@tailwind` 指令 | 同上 | 无既有 CSS 变量命名需沿用 |
| 现有 UI 硬编码 `bg-slate-*`（16×`bg-slate-800`、12×`text-slate-300`…），`<html class="dark">` 固定深色 | `src/components/*.tsx`、`index.html` | 迁移路径见 §9，先替换语义层再谈视觉 |
| 组件仅 7 个（836 行），视口 `Viewport3D.tsx` 471 行 | `ls src/components` | 重构成本低，**现在建立 token 体系收益最大** |
| 依赖：React 19 / Vite 6 / Tailwind 3.4 / lucide-react 0.460 / three 0.170 / zustand 5 | `package.json` | 图标用 lucide，需按 SF Symbols 的笔画粗细校正（`strokeWidth=1.5`） |
| 必须完全离线 | 任务约束 | 字体只能 `-apple-system` / `Segoe UI Variable` / `system-ui`；无 Google Fonts、无 CDN |

> **结论性观察**：这是"新建设计系统"而不是"改造旧皮肤"。Tailwind 3.4 的 `theme.extend` 足够承载全部 token，**不需要升级 Tailwind 4**（v4 的 CSS-first config 更好，但会牵动 postcss/browserslist 与现有 7 个组件，本轮收益不抵风险；若升级，本报告的 token 表可直接映射为 `@theme`）。

---

## 2. 设计原则（从 HIG 抽出来，加 CAD 修正）

### 2.1 两层模型（HIG 原文级约束）

> **[HIG Materials]** "Liquid Glass forms a distinct functional layer for controls and navigation elements — like tab bars and sidebars — that floats above the content layer."
> **[HIG Materials]** "**Don't use Liquid Glass in the content layer.** … Instead, use standard materials for elements in the content layer, such as app backgrounds."

映射到 AETHER-CAD：

| 层 | 内容 | 材质 |
|---|---|---|
| **功能层（Floating / Functional）** | 顶部工具栏条、侧边栏（源列表）、浮出面板、菜单、popover、tooltip、HUD | Liquid Glass 近似（`backdrop-filter`）或半透明材质 |
| **内容层（Content）** | 3D 视口、表格、属性表单、数值 inspector、代码/diff 视图、日志 | **不透明**。`surface-1/2/3` 实色，允许微半透明（≥92%）但不 blur |
| **窗口底（Window）** | 页面根背景 | 实色（`--surface-canvas`） |

三条铁律（可直接做 code review 检查项）：
- **R1 内容层无 blur**：`backdrop-filter` 只允许出现在 `[data-layer="floating"]` 子树。
- **R2 玻璃不叠玻璃**：`[data-layer="floating"]` 内部再浮出的元素（菜单、tooltip）用 **不透明度填充**，不用 blur。
  （**[WWDC25 219]** "When placing elements on top of Liquid Glass, avoid applying the material to both layers."）
- **R3 一层滚动边缘效果**：同一个滚动容器不混用 soft/hard 两种边缘处理。

### 2.2 工业密度的三条修正（对消费级 HIG 的有意偏离）

> 依据：**[二手] Professional Tools Should Stop Chasing Consumer-App Simplicity** — "Commands need stable locations so the hand can learn them. Menus optimize the first screenshot at the expense of the thousandth interaction. … Excess whitespace also has a direct cost: less canvas. On a spatial tool, the canvas is not background. It is the work."

| 修正 | Apple 消费级默认 | CAD 该改成 | 理由 |
|---|---|---|---|
| **C1 尺寸阶梯整体下调一档** | 正文 13 / 控件 28 / 行高 28–44 | 正文 13（不变）/ 控件 24 / 表格行 22 / 菜单项 24 | 屏幕上要同时放 20+ 个参数、8 列属性。Apple 自己也是这么做的：Activity Monitor / Xcode 的 inspector 用 `.controlSize(.small)`（**[二手]** WWDC25 310） |
| **C2 玻璃面积限制** | 侧边栏 1/4 屏 + 工具栏 + inspector 全部玻璃 | 只允许 **工具栏条 + 侧边栏** 两块玻璃；inspector 实色 | 3D 视口全屏在跑 WebGL，玻璃面积直接等价于每帧采样成本（§5.3）；且数表在玻璃上可读性差 |
| **C3 动效克制** | 全系统 spring（`.snappy`/`.bouncy`） | 只保留 hover/press/popover/disclosure；**相机与视口不做 UI 动效** | CAD 用户每秒都在 orbit/pan，视口上任何 UI 动效都是噪声；且视口动效会与 WebGL 渲染争帧（[二手] WWDC26 289 "avoid motion on frequent interactions"） |

### 2.3 层级表达：深度来自「厚度差」，不是「处处毛玻璃」

Apple 用 `ultraThin → thin → regular → thick` 表达层级。反例是"全屏统一玻璃"，那样层级反而丢失（**[二手]** macOS 视觉层分析：Hierarchy through depth）。本规范用**三档不透明度 + 一层 blur** 表达：
`canvas(0) < surface-1 < surface-2 < floating(72% + blur) < popover(96% 实色)`。

---

## 3. Design Tokens

> 全部 token 以 **CSS 自定义属性**为唯一真源，Tailwind `theme.extend` 只做别名映射。理由：`light-dark()` 一行搞定双主题；未来升 Tailwind 4 时 token 不用重写。

### 3.1 颜色

#### 3.1.1 系统 accent 与语义色（取自 HIG 2025 数值表，**[HIG]** 官方 RGB）

| 角色 | Light | Dark | 提高对比度 Light | 提高对比度 Dark | 用途 |
|---|---|---|---|---|---|
| **blue / accent** | `#0088FF` | `#0091FF` | `#1E6EF4` | `#5CB8FF` | 唯一主色：主按钮背景、选中态、焦点环、进度 |
| red / destructive | `#FF383C` | `#FF4245` | `#E9152D` | `#FF6165` | 破坏性操作、错误、约束冲突 |
| orange | `#FF8D28` | `#FF9230` | `#C55300` | `#FFA056` | 警告、未保存外部修改 |
| yellow | `#FFCC00` | `#FFD600` | `#A16A00` | `#FEDF43` | 隔离/抑制、草图未全约束 |
| green | `#34C759` | `#30D158` | `#008932` | `#4AD968` | 完全约束、校验通过、布尔成功 |
| mint | `#00C8B3` | `#00DAC3` | `#008575` | `#54DFCB` | 次要成功 / 特征树分支 |
| teal | `#00C3D0` | `#00D2E0` | `#008198` | `#3BDDEC` | 曲面类特征 |
| cyan | `#00C0E8` | `#3CD3FE` | `#00B7E8`→`#007EAE` | `#6DD9FF` | 参考几何 |
| indigo | `#6155F5` | `#6D7CFF` | `#5648DE` | `#A7AAFF` | 装配层级 |
| purple | `#CB30E0` | `#DB34F2` | `#B02FC2` | `#EA8DFF` | 参数/表达式 |
| pink | `#FF2D55` | `#FF375F` | `#E7124D` | `#FF8AC4` | 注释/批注 |
| brown | `#AC7F5E` | `#B78A66` | `#956D51` | `#DBA679` | 材质/物理属性 |

> 使用纪律（**[HIG Color]**）：颜色只承载"含义"，不承载"装饰"。**同一视图内最多 2 个 prominent 元素**；主操作用"背景染色"而不是"图标染色"。深色主题下 `blue` 用于文字时降到 `#5CB8FF` 以保证 4.5:1。

#### 3.1.2 中性灰阶（**[本文]** Apple 未公布 macOS 灰阶 hex，按下述实测/推导值调）

灰阶必须带一点点冷调（R 略低于 B），纯中性灰在 macOS 观感上会"发脏"。

| token | Light | Dark | 用途 |
|---|---|---|---|
| `--gray-0` | `#FFFFFF` | `#1C1C1E` | 视口外最亮/最暗面 |
| `--surface-canvas` | `#ECECEE` | `#1A1A1C` | 窗口底（视口容器之外） |
| `--surface-1` | `#F7F7F8` | `#242426` | 面板/侧边栏实色底、表格斑马行基色 |
| `--surface-2` | `#FFFFFF` | `#2C2C2E` | 内容卡片、输入框底 |
| `--surface-3` | `#E8E8EA` | `#3A3A3C` | 凹陷区（表格头、代码块） |
| `--fill-primary` | `rgba(0,0,0,.06)` | `rgba(255,255,255,.10)` | 控件常态填充（secondary button） |
| `--fill-hover` | `rgba(0,0,0,.09)` | `rgba(255,255,255,.14)` | hover |
| `--fill-press` | `rgba(0,0,0,.14)` | `rgba(255,255,255,.20)` | active/pressed |
| `--text-primary` | `#1D1D1F` | `#F5F5F7` | 正文（`labelColor`） |
| `--text-secondary` | `rgba(0,0,0,.55)` | `rgba(235,235,245,.60)` | 次要标签（`secondaryLabelColor`） |
| `--text-tertiary` | `rgba(0,0,0,.35)` | `rgba(235,235,245,.38)` | 占位、单位后缀 |
| `--text-quaternary` | `rgba(0,0,0,.20)` | `rgba(235,235,245,.22)` | 水印、禁用标签 |
| `--separator` | `rgba(0,0,0,.10)` | `rgba(255,255,255,.12)` | hairline 分隔线 |
| `--border-strong` | `rgba(0,0,0,.22)` | `rgba(255,255,255,.26)` | 输入框边、分组框边 |
| `--selection-bg` | `#0088FF` | `#0091FF` | 键盘窗口选中（`selectedContentBackgroundColor`） |
| `--selection-bg-inactive` | `#DCDCDC` | `#3F3F42` | 非活动窗口选中（`unemphasized…`） |
| `--focus-ring` | `rgba(0,136,255,.55)` | `rgba(0,145,255,.65)` | `keyboardFocusIndicatorColor` |

#### 3.1.3 对比度约束（可自动化检查）

| 文本 | 最小对比度 | 检查对象 |
|---|---|---|
| ≤17px 正文 | **4.5:1** | `text-primary` / `text-secondary` on `surface-1..3` |
| ≥18px 或 bold | **3:1** | 面板标题、节点大标签 |
| 图标/描边（非文本） | **3:1** | lucide 图标、选框、焦点环 |
| 分级色（红/黄/绿）作文字 | 4.5:1 | 深色下必须换 `increased-contrast` 变体 |
| 玻璃上的文字 | 4.5:1 **在最坏背景上** | 见 §5.3「文字底衬不依赖 blur」 |

**硬规则**：玻璃面上的文字必须自带 ≥1 层不透明底衬（`text-shadow` 不算，会糊）。做法：`background: color-mix(in srgb, var(--surface-1) 78%, transparent)` 垫在文字层，而不是靠 `saturate(180%)` 撑对比。

### 3.2 字体

#### 3.2.1 字体栈（纯系统字体，离线可用）

```css
--font-ui:
  -apple-system, BlinkMacSystemFont,        /* macOS/iOS → SF Pro */
  "SF Pro Text", "SF Pro Display",          /* 显式安装时 */
  "Segoe UI Variable Text", "Segoe UI",     /* Windows 11 / Windows 10 */
  system-ui, "Helvetica Neue", Arial,
  "Noto Sans", "Microsoft YaHei", sans-serif;
--font-mono:
  ui-monospace, "SF Mono", "SFMono-Regular", Menlo, Consolas,
  "Cascadia Mono", "Liberation Mono", monospace;
```

要点：
- `-apple-system` **必须排第一**（macOS 上 Chromium 会解析成 SF Pro，且自动启用 optical size）。
- Windows 上回退到 `Segoe UI Variable Text`（Win11）比 `Segoe UI` 更接近 SF 的字重分布；**不要**为 Windows 引入 Inter/Roboto（离线承诺 + 观感不一致）。
- 中文回退 `Microsoft YaHei`（Win）/`PingFang SC`（mac，由 `-apple-system` 自动接管）。中文字号需比西文 +0.5~1px 才等视觉大小 → 见 §9「中文微调」。
- **数字必须 `tabular-nums`**：`font-variant-numeric: tabular-nums`（**[HIG Typography]** "Use monospaced digits for changing numbers"）。

#### 3.2.2 字号阶梯（macOS pt，1pt ≈ 1px @1x）

| token | size / line-height | weight | letter-spacing | 用途（CAD 落位） |
|---|---|---|---|---|
| `text-caption2` | 10 / 13 | 400 | **+0.12px** | 快捷键提示、badge 数字、最小标注（HIG 下限 10px，不可再小） |
| `text-caption` | 11 / 13 | 400 | +0.06px | 单位后缀、坐标读数、时间戳 |
| `text-footnote` | 11 / 14 | 400 | +0.06px | tooltip、辅助说明、状态栏 |
| `text-subhead` | 11 / 14 | 500 | +0.06px | 面板分组标题、表格列头 |
| `text-callout` | 12 / 15 | 400 | 0 | 二期密度文本（参数行 label、菜单项可选） |
| **`text-body`** | **13 / 16** | **400** | **−0.08px** | **默认正文**：面板行、表单、按钮、菜单、状态栏 |
| `text-body-em` | 13 / 16 | 500 | −0.08px | 强调正文：当前文档名、选中行标题 |
| `text-title3` | 15 / 20 | 600 | −0.23px | 面板标题、sheet 标题 |
| `text-title2` | 17 / 22 | 400（em: 700） | −0.43px | inspector 区块大标题、空态标题 |
| `text-title1` | 22 / 26 | 400 | −0.26px | 欢迎页/关于页标题 |
| `text-largeTitle` | 26 / 32 | 400 | +0.22px | 仅启动页/空白工程页，**CAD 主界面不用** |
| `text-num` | 12 / 16 | 400 | 0 + `tabular-nums` | 表格数值列、坐标、尺寸标注 |
| `text-num-mono` | 12 / 16 | 400 | 0 | 表达式编辑器、G-code、日志 |

**字距（letter-spacing）是这套语言最有效的"像不像"开关**（**[HIG Typography]** macOS tracking 表，单位 pt，@1x 即 px）：

```
10pt +0.12   11pt +0.06   12pt  0.00   13pt −0.08   14pt −0.15
15pt −0.23   16pt −0.31   17pt −0.43   18pt −0.44   20pt −0.45
22pt −0.26   24pt +0.07   26pt +0.22
```

实现建议：把上表写成 `text-{step}` 的 `letterSpacing` 值（§3.8），**不要**用 `tracking-tight/wide` 这类 Tailwind 预设（数值不对）。

**字重纪律**（**[HIG Typography]**）：只用 **400 / 500 / 600 / 700**；禁用 100–300（Light/Thin 在小字号下不可读）。层级优先用"字重 + 颜色"而不是"再加一个新字号"——这也是控制字号数量（13 档里 CAD 界面实际只用到 8 档）的关键。

### 3.3 间距

4px 基准网格，**只允许**下列值（否则会出现在 5px/7px/9px 这类"手抖值"，一眼看出是拼的）：

```
--space-0: 0      --space-1: 2px    --space-2: 4px     --space-3: 6px
--space-4: 8px    --space-5: 12px   --space-6: 16px    --space-7: 20px
--space-8: 24px   --space-9: 32px   --space-10: 40px   --space-11: 48px
```

| 场景 | 值 |
|---|---|
| 图标 ↔ 文字 | 6px（`space-3`） |
| 图标按钮内边距（16px 图标 / 24px 控件） | 4px（`space-2`） |
| 相邻工具栏分组 | 8px（`space-4`）；分组内 2px |
| 面板内边距 | 12px（`space-5`），紧凑模式 8px |
| 面板分组之间 | 16px + 1px hairline |
| 表格单元 padding | 竖直 0（行高控制）/ 水平 8px |
| 表单 label ↔ 控件 | 8px；行间 6px |
| 弹层与触发器距离 | 4–6px |
| sheet / 对话框内边距 | 20px |

**偶数纪律**：除了 hairline 与 `2px` 细分隔，**所有值必须是 4 的倍数**。HDMI/125% DPR 下 3px/5px 会被渲染成 4px/6px 的模糊边。

### 3.4 圆角（含 concentric 嵌套）

| token | 值 | 用途 |
|---|---|---|
| `--radius-window` | 26px（带工具栏）/ 16px（仅标题栏） | 自绘窗口外框（若走 Tauri）。**[实测]** macOS 26：Calculator 26 / Chrome 20 / TextEdit·Telegram 16 / Word 12（老 app 未适配）；曲线是**指数 2.5 的超椭圆**，非正圆角 |
| `--radius-sheet` | 16px | 模态 sheet、命令面板 |
| `--radius-panel` | 12px | 浮动面板、侧边栏（inset 形态） |
| `--radius-card` | 12px | 卡片、分组框（group box） |
| `--radius-menu` | 10px | 菜单、popover、上下文菜单、tooltip |
| `--radius-control-lg` | 8px | 大按钮、搜索框（`controlSize: large`） |
| `--radius-control` | 6px | 常规按钮、输入框、popup button、segmented 外框 |
| `--radius-control-sm` | 5px | 紧凑控件（22px 高）、segmented 内部滑块 |
| `--radius-chip` | 6px | 标签/badge |
| `--radius-full` | 9999px | 圆形按钮、toggle 轨道 |

**Concentric 规则**（**[WWDC25 310/356]**，Apple 用三种形状：`fixed` / `capsule` / `concentric`；`r_inner = r_outer − padding`）：

```css
/* 容器 padding = 8px，子元素圆角自动同心：12 − 8 = 4 */
.panel      { --r: 12px; border-radius: var(--r); padding: 8px; }
.panel > *  { border-radius: max(2px, calc(var(--r) - 8px)); }

/* 通用工具类（Tailwind plugin 形式） */
@layer utilities {
  .rounded-concentric {
    border-radius: calc(var(--r-outer, 12px) - var(--gap, 8px));
  }
}
```

三条可执行判据：
1. **贴窗口/面板边缘的元素，圆角必须参与 concentric 计算**，不允许硬编码；
2. 嵌套超过 2 层时用 `max(2px, …)` 兜底，否则内层会变成直角（观感"被切掉"）；
3. **大尺寸=胶囊，小尺寸=圆角矩形**：**[二手]** WWDC25 356 — mini/small/regular 保持圆角矩形以维持水平密度，`large/extraLarge` 才是 capsule。**工业软件不要用 capsule 做常规按钮**，只在工具栏单个 prominent 动作("执行布尔"/"开始仿真")上用。

**超椭圆**（可选加分项）：Chromium 已支持 `corner-shape: squircle`，比 `border-radius` 更接近 Apple 的超椭圆曲线（指数 2.5）：
```css
.window { border-radius: 26px; corner-shape: squircle; } /* 需 Chromium 139+；本机 158 可用，建议运行时探测后再用 */
```
`corner-shape` 不支持时退回普通 `border-radius`，视觉效果差异仅在 26px 以上的大圆角可辨 → **只用在窗口/大面板，不要用在 6px 控件上**。

### 3.5 阴影 / 高光 / 描边

macOS 的立体感来自 **"1px 描边 + 低密度多层阴影 + 顶部内高光"** 三件套，而不是一团大黑影。

```css
/* 控件（按钮/输入框） */
--shadow-control:
  0 0.5px 1px rgba(0,0,0,.10),
  0 0 0 0.5px rgba(0,0,0,.08);

/* 浮层：菜单 / popover / tooltip */
--shadow-popover:
  0 0 0 0.5px rgba(0,0,0,.10),
  0 4px 12px -2px rgba(0,0,0,.14),
  0 12px 32px -8px rgba(0,0,0,.22);

/* 面板 / sheet */
--shadow-panel:
  0 0 0 0.5px rgba(0,0,0,.12),
  0 2px 8px rgba(0,0,0,.08),
  0 16px 48px -12px rgba(0,0,0,.30);

/* 深色模式：阴影加深 + 顶部内高光（这是"金属感"的来源） */
[data-theme="dark"] {
  --shadow-control: 0 0.5px 1px rgba(0,0,0,.45), 0 0 0 0.5px rgba(255,255,255,.10);
  --shadow-popover: 0 0 0 0.5px rgba(255,255,255,.10), 0 8px 28px -6px rgba(0,0,0,.60);
  --shadow-panel:   0 0 0 0.5px rgba(255,255,255,.10), 0 20px 60px -16px rgba(0,0,0,.75),
                    inset 0 0.5px 0 rgba(255,255,255,.14);
  --shadow-inner-highlight: inset 0 0.5px 0 rgba(255,255,255,.12);
}
```

**hairline**：macOS 的分隔线是"1 物理像素、低透明度"，不是 1 CSS px 实色灰。
- 推荐：`box-shadow: inset 0 0 0 1px var(--separator)` 或 `border: 1px solid var(--separator)`，颜色用 `rgba(0,0,0,.10)`/`rgba(255,255,255,.12)`。
- **不要**用 `0.5px` 做布局边框（125%/150% DPR 下会消失或变 2px 抖动）；`0.5px` 只允许出现在 box-shadow 里（阴影本来就不对齐像素）。
- 分隔线**不参与布局**（用 `::after` 或 `box-shadow`），否则 1px 会让 22px 行高变成 23px，破坏密度网格。

### 3.6 材质与透明度分级

| 材质 | Light | Dark | blur | 用途 | 性能等级 |
|---|---|---|---|---|---|
| `mat-chrome`（不透明功能层） | `surface-1` 100% | `#242426` 100% | 0 | **inspector/表格/表单**（CAD 例外） | ★ 免费 |
| `mat-thin` | `rgba(252,252,253,.62)` | `rgba(36,36,38,.58)` | 18px + sat 170% | 顶部工具栏条（覆盖视口） | ★★★ 贵 |
| `mat-regular` | `rgba(248,248,250,.72)` | `rgba(28,28,30,.72)` | 24px + sat 180% | 侧边栏、浮动面板 | ★★★ 贵 |
| `mat-thick` | `rgba(245,245,247,.86)` | `rgba(22,22,24,.86)` | 32px + sat 160% | 菜单在杂乱内容上、HUD | ★★ 中 |
| `mat-popover`（伪玻璃） | `rgba(255,255,255,.96)` | `rgba(44,44,46,.96)` | 8px | 菜单、popover、tooltip（**不叠玻璃，故压到 8px**） | ★ 便宜 |
| `mat-scrim` | `rgba(0,0,0,.35)` | `rgba(0,0,0,.35)` | 0 | 明亮内容上的 clear glass 底衬（**[HIG]** 35% 暗化层） | ★ 免费 |

**"玻璃不叠玻璃"的落地**：`mat-popover` 的 8px blur 只在它覆盖的是**不透明内容层**时生效；若它覆盖在 `mat-regular` 上（例如侧边栏里弹菜单），直接降级为 `mat-chrome` 实色（或 96% 不透明 + 无 blur）。

### 3.7 控件尺寸 / 图标尺寸 / 描边粗细

| token | 值 | 说明 |
|---|---|---|
| `--control-xs` | 20px | HIG 最小命中 20×20；仅用于表格内 inline 动作（**[二手]** HIG Accessibility） |
| `--control-sm` | 22px | 紧凑行内控件、表格行内 stepper、inspector 数值框 |
| **`--control-md`** | **24px** | **常规按钮/输入框/popup button**（**[实测]** Sequoia 常规 push button 22dp，Tahoe 增高约 2pt；**[二手]** 常规 pop-up button 24pt） |
| `--control-lg` | 32px | 主操作、工具栏 prominent、搜索框放大态 |
| `--hit-min` | 28×28 | **命中区**（不是视觉高度）：小控件的 `::after` 撑开 |
| `--row-compact` | 22px | 密集表格行、特征树行 |
| `--row-regular` | 24px | 常规列表/菜单项 |
| `--row-comfortable` | 28px | 侧边栏行、设置行 |
| `--bar-toolbar` | 36px（紧凑）/ 40px（标准） | 顶部工具栏条高度 |
| `--bar-status` | 22px | 底部状态栏（HIG：状态栏只放非关键信息） |
| `--tab-height` | 28px | 文档标签 / segmented |

图标（lucide-react）：**SF Symbols 的视觉重量在 16px 上大致等于 lucide 的 `strokeWidth=1.5`**（lucide 默认 2 偏重）。

| 场景 | 尺寸 | strokeWidth |
|---|---|---|
| 菜单项、工具栏按钮、行内主图标 | 16 | 1.5 |
| 紧凑行 / 行内动作 / chip 内 | 14 | 1.5 |
| 表格内 kind 图标、二级动作 | 12 | 1.75 |
| 面板标题、空态主图标 | 20 | 1.5 |
| 大按钮、欢迎页 | 24 | 1.5 |

实现：`<Icon size={16} strokeWidth={1.5} absoluteStrokeWidth />` —— **`absoluteStrokeWidth` 必须开**，否则缩放图标时笔画会一起缩放，16px 和 20px 的视觉重量不一致（这是用 lucide 冒充 SF Symbols 最容易露馅的地方）。

### 3.8 → `tailwind.config.js`（可直接粘）

```javascript
/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        // —— 语义层（值来自 CSS 变量，见 §3.8.b）——
        accent:      { DEFAULT: "rgb(var(--accent) / <alpha-value>)", fg: "rgb(var(--accent-fg) / <alpha-value>)" },
        canvas:      "rgb(var(--surface-canvas) / <alpha-value>)",
        surface: {
          1: "rgb(var(--surface-1) / <alpha-value>)",
          2: "rgb(var(--surface-2) / <alpha-value>)",
          3: "rgb(var(--surface-3) / <alpha-value>)",
        },
        fill:        { DEFAULT: "var(--fill-primary)", hover: "var(--fill-hover)", press: "var(--fill-press)" },
        ink:         { DEFAULT: "var(--text-primary)", 2: "var(--text-secondary)", 3: "var(--text-tertiary)", 4: "var(--text-quaternary)" },
        separator:   "var(--separator)",
        border:      { DEFAULT: "var(--separator)", strong: "var(--border-strong)" },
        selection:   { DEFAULT: "var(--selection-bg)", inactive: "var(--selection-bg-inactive)" },
        focus:       "var(--focus-ring)",
        // —— 状态色（HIG 语义色，light/dark 由 CSS 变量切换）——
        status: {
          red: "var(--sys-red)", orange: "var(--sys-orange)", yellow: "var(--sys-yellow)",
          green: "var(--sys-green)", mint: "var(--sys-mint)", teal: "var(--sys-teal)",
          cyan: "var(--sys-cyan)", indigo: "var(--sys-indigo)", purple: "var(--sys-purple)",
          pink: "var(--sys-pink)", brown: "var(--sys-brown)",
        },
      },

      fontFamily: {
        ui: ["-apple-system", "BlinkMacSystemFont", "SF Pro Text", "SF Pro Display",
             "Segoe UI Variable Text", "Segoe UI", "system-ui", "Helvetica Neue",
             "Arial", "Noto Sans", "Microsoft YaHei", "sans-serif"],
        mono: ["ui-monospace", "SF Mono", "SFMono-Regular", "Menlo", "Consolas",
               "Cascadia Mono", "Liberation Mono", "monospace"],
      },

      fontSize: {
        caption2:   ["10px", { lineHeight: "13px", letterSpacing: "0.12px", fontWeight: "400" }],
        caption:    ["11px", { lineHeight: "13px", letterSpacing: "0.06px", fontWeight: "400" }],
        footnote:   ["11px", { lineHeight: "14px", letterSpacing: "0.06px", fontWeight: "400" }],
        subhead:    ["11px", { lineHeight: "14px", letterSpacing: "0.06px", fontWeight: "500" }],
        callout:    ["12px", { lineHeight: "15px", letterSpacing: "0px",    fontWeight: "400" }],
        body:       ["13px", { lineHeight: "16px", letterSpacing: "-0.08px", fontWeight: "400" }],
        "body-em":  ["13px", { lineHeight: "16px", letterSpacing: "-0.08px", fontWeight: "500" }],
        title3:     ["15px", { lineHeight: "20px", letterSpacing: "-0.23px", fontWeight: "600" }],
        title2:     ["17px", { lineHeight: "22px", letterSpacing: "-0.43px", fontWeight: "400" }],
        title1:     ["22px", { lineHeight: "26px", letterSpacing: "-0.26px", fontWeight: "400" }],
        largeTitle: ["26px", { lineHeight: "32px", letterSpacing: "0.22px",  fontWeight: "400" }],
        num:        ["12px", { lineHeight: "16px", letterSpacing: "0px",    fontWeight: "400" }],
      },

      spacing: {
        0: "0px", 1: "2px", 2: "4px", 3: "6px", 4: "8px",
        5: "12px", 6: "16px", 7: "20px", 8: "24px",
        9: "32px", 10: "40px", 11: "48px", 12: "64px",
      },

      borderRadius: {
        control:    "6px",
        "control-sm":"5px",
        "control-lg":"8px",
        chip:       "6px",
        menu:       "10px",
        panel:      "12px",
        card:       "12px",
        sheet:      "16px",
        window:     "26px",
      },

      boxShadow: {
        control:  "0 0.5px 1px rgba(0,0,0,.10), 0 0 0 0.5px rgba(0,0,0,.08)",
        popover:  "0 0 0 0.5px rgba(0,0,0,.10), 0 4px 12px -2px rgba(0,0,0,.14), 0 12px 32px -8px rgba(0,0,0,.22)",
        panel:    "0 0 0 0.5px rgba(0,0,0,.12), 0 2px 8px rgba(0,0,0,.08), 0 16px 48px -12px rgba(0,0,0,.30)",
        focus:    "0 0 0 3px var(--focus-ring)",
        "focus-sm":"0 0 0 2px var(--focus-ring)",
      },

      backdropBlur: { thin: "18px", regular: "24px", thick: "32px", popover: "8px" },

      transitionTimingFunction: {
        "out-apple":  "cubic-bezier(0.25, 1, 0.5, 1)",     // 出场：快起慢收
        "in-apple":   "cubic-bezier(0.4, 0, 1, 1)",        // 入场（关闭）
        "io-apple":   "cubic-bezier(0.32, 0.72, 0, 1)",    // 位移/尺寸
        "snappy":     "cubic-bezier(0.34, 1.28, 0.64, 1)", // spring 近似，允许 ≤3% 过冲
      },
      transitionDuration: { instant: "0ms", fast: "100ms", base: "150ms", slow: "200ms" },

      height: { control: "24px", "control-sm": "22px", "control-lg": "32px",
                row: "24px", "row-compact": "22px", "row-comfortable": "28px",
                toolbar: "40px", "toolbar-compact": "36px", status: "22px", tab: "28px" },
      minHeight: { hit: "28px" },

      zIndex: { base: "0", chrome: "10", popover: "40", modal: "50", toast: "60", tooltip: "70" },
    },
  },
  plugins: [
    // concentric 圆角工具类，见 §3.4
    function ({ addUtilities }) {
      addUtilities({
        ".rounded-concentric": { borderRadius: "calc(var(--r-outer,12px) - var(--gap,8px))" },
        ".hairline-b": { boxShadow: "inset 0 -1px 0 0 var(--separator)" },
        ".hairline-t": { boxShadow: "inset 0 1px 0 0 var(--separator)" },
        ".tnum": { fontVariantNumeric: "tabular-nums" },
      });
    },
  ],
};
```

### 3.8.b `src/styles/tokens.css`（唯一真源，配合 `color-scheme`）

```css
:root {
  color-scheme: light dark;   /* 让 light-dark() 与原生控件跟随 */

  /* 语义色：light-dark(浅色值, 深色值) */
  --accent:      light-dark(0 136 255, 0 145 255);
  --surface-canvas: light-dark(236 236 238, 26 26 28);
  --surface-1:   light-dark(247 247 248, 36 36 38);
  --surface-2:   light-dark(255 255 255, 44 44 46);
  --surface-3:   light-dark(232 232 234, 58 58 60);
  --text-primary:   light-dark(29 29 31, 245 245 247);
  --separator:      light-dark(rgb(0 0 0 / .10), rgb(255 255 255 / .12));
  --focus-ring:     light-dark(rgb(0 136 255 / .55), rgb(0 145 255 / .65));
  --fill-primary:   light-dark(rgb(0 0 0 / .06),  rgb(255 255 255 / .10));
  --fill-hover:     light-dark(rgb(0 0 0 / .09),  rgb(255 255 255 / .14));
  --fill-press:     light-dark(rgb(0 0 0 / .14),  rgb(255 255 255 / .20));

  /* 系统语义色 */
  --sys-red:    light-dark(255 56 60,  255 66 69);
  --sys-orange: light-dark(255 141 40, 255 146 48);
  --sys-yellow: light-dark(255 204 0,  255 214 0);
  --sys-green:  light-dark(52 199 89,  48 209 88);
  --sys-mint:   light-dark(0 200 179,  0 218 195);
  --sys-teal:   light-dark(0 195 208,  0 210 224);
  --sys-cyan:   light-dark(0 192 232,  60 211 254);
  --sys-indigo: light-dark(97 85 245,  109 124 255);
  --sys-purple: light-dark(203 48 224, 219 52 242);
  --sys-pink:   light-dark(255 45 85,  255 55 95);
  --sys-brown:  light-dark(172 127 94, 183 138 102);
}
```

> `light-dark()` 需要 `color-scheme` 生效。手动切主题时用 `data-theme="dark"` 覆盖 `color-scheme: dark` 即可，语义色不需要重复写两遍。
> 注意 `rgb(var(--x) / <alpha-value>)` 里 `--x` 存的是**空格分隔的分量**，所以 `light-dark()` 里也必须写分量而非 `#hex`。若想用 hex，则 `--accent: light-dark(#0088FF, #0091FF)` 并把 Tailwind 改成 `color: "var(--accent)"`（会失去 `/50` 透明度简写，二选一）。

---

## 4. 组件规范

统一状态语言（所有交互控件共用，先定义再逐组件复用）：

| 状态 | Light | Dark | 备注 |
|---|---|---|---|
| normal | `fill-primary`(6%) 或透明（工具栏项） | 10% | |
| hover | `fill-hover`(9%)，120ms | 14% | 仅 `@media (hover: hover)`；触屏不要 hover 残留 |
| active/pressed | `fill-press`(14%) + `scale(0.98)` 或背景加深 | 20% | 按下必须**立刻**有反馈（**[HIG Buttons]** "Always include a press state"） |
| selected | `accent` 背景 + 白字；列表用 `selection-bg` | 同 | 非活动窗口必须换成 `selection-inactive`（**[HIG Color]**） |
| disabled | 文字 `text-quaternary`，填充 40%，**无 hover** | 同 | 不做"灰色实心按钮"，会误导可点 |
| focus-visible | `box-shadow: 0 0 0 3px var(--focus-ring)`（紧凑控件 2px） | 同 | **只在键盘触发**，`outline: none` 必须配 `:focus-visible` |
| loading | 保持尺寸、内容替换为 spinner、`aria-busy` | 同 | 不允许布局跳动 |

### 4.1 窗口标题栏 + 红绿灯 —— **结论：本轮不做**

| 项 | 内容 |
|---|---|
| **现状** | `--app` 窗口在 Windows 上带原生标题栏（最小化/最大化/关闭由 OS 绘制）；macOS 上本来就是真红绿灯 |
| **为什么不做假红绿灯** | ① 页面内画的红绿灯必然出现在原生标题栏**下方** → 一眼假；② 圆点必须可拖拽窗口（`-webkit-app-region: drag` 是 Electron 私有，Chromium `--app` 不支持）→ 视觉承诺了拖拽却拖不动，属于"交互谎言"；③ 关闭/最大化语义只能 `window.close()`/`window.resizeTo()`，后者浏览器禁用 |
| **该做什么** | ① 接受原生标题栏，页面顶部做 **`toolbar` 条（40px）**，与原生标题栏视觉分离（一条 hairline + 材质）；② 标题**低于 15 字符且不是产品名**（**[HIG Toolbars]**），这里放**文档名**（`bracket_v3.step`）；③ 右侧 trailing 区固定：搜索、inspector 开关、唯一 prominent 动作 |
| **什么时候可以真做** | 只有把外壳换成 Tauri（`titleBarStyle: "Overlay"` + `hiddenTitle`）或 Electron（`frame:false` + `-webkit-app-region:drag`）。届时：红绿灯 3×12px、间距 8px、left padding 20px；窗口圆角 26px（squircle）；`titleBarStyle` 需返回 `trafficLightPosition`。**这是一次独立的重构任务，不要混在本轮里** |
| **备选（折中）** | 用 `<meta name="theme-color">` + 深色页面让 Windows 原生 caption 变成深色（Chromium 跟随 `color-scheme`），观感已接近一大半，成本 0 |

### 4.2 统一工具栏（unified toolbar，图标 + 小字标签）

| 项 | 规范 |
|---|---|
| 用途 | 全局命令：新建/打开/保存、布尔、测量、视图、仿真。**所有工具栏命令必须同时存在于菜单栏**（**[HIG macOS]** 用户可能隐藏工具栏） |
| 尺寸 | 条高 40px（紧凑 36px）；按钮 28×28；图标 16px / stroke 1.5；带文字标签时按钮自适应宽（icon 12px label，高 28） |
| 分组 | **最多 3 组**（**[HIG Toolbars]** "aim for a maximum of three"）：leading = 文档导航；center = 常用工具；trailing = 搜索 / 面板开关 / More / 唯一 prominent |
| 状态 | normal 透明；hover `fill-hover`；active（工具已选中）`fill-press` + 图标变 `accent`；disabled 图标 `text-quaternary`；focus 2px 环 |
| 深色 | 条背景 `mat-thin`；图标 `ink-2`；选中项图标 `accent`（= dark `#0091FF`）。**图标默认单色**，只有"激活工具"才染色（**[HIG Color]** 不要让整个工具栏都是彩色图标） |
| Tailwind 要点 | `h-toolbar sticky top-0 z-chrome flex items-center gap-4 px-4 border-b border-separator bg-surface-1/60 backdrop-blur-regular`；分组之间 `<div class="w-px h-4 bg-separator mx-2" />` |
| a11y | `<div role="toolbar" aria-label="主工具栏">`；每个按钮 `aria-pressed`（toggle 工具）/`aria-keyshortcuts="B"`；kbd 分组用 `role="group"` + `aria-label`；`<button>` 而非 `div`，禁用用 `aria-disabled` + `tabIndex={-1}` 之外的正常 focus（不要 `disabled` 导致无法被发现原因） |
| CAD 加成 | 工具按钮 **长按/右键出下拉**（对应 macOS 的"tool with menu"：`ToolSettingsMenu`），图标右下角加 2px 小三角，不占额外宽度 |

### 4.3 Segmented control

| 项 | 规范 |
|---|---|
| 用途 | 互斥的 2–5 个模式：视图（透视/正交）、显示（线框/着色）、基准面（XY/YZ/ZX） |
| 尺寸 | 高 24px（紧凑 22）；轨道内边距 2px；分段内边距 8px 横；分段圆角 `radius-control-sm`(5)，外框 `radius-control`(6)，**满足 concentric** |
| 视觉 | 轨道：`bg-fill-primary` + `inset 0 0 0 0.5px separator`；选中段：`bg-surface-2` + `shadow-control`（"滑块"效果），文字 `ink-1` 500；未选：`ink-2` 400 |
| 状态 | hover（未选段）`fill-hover`；按下即时迁移滑块；disabled 轨道 40%、文字 `ink-4`；focus 整个轨道显示 2px 环 |
| 深色 | 轨道 `rgba(255,255,255,.08)`；选中段 `#3A3A3C` + `inset 0 0 0 .5px rgba(255,255,255,.10)`；文字不变 |
| Tailwind | `inline-flex h-control p-[2px] rounded-control bg-fill shadow-[inset_0_0_0_0.5px_var(--separator)]` + 选中段 `rounded-control-sm bg-surface-2 shadow-control` |
| a11y | 用 `role="radiogroup"` + `role="radio"` `aria-checked`（语义是"选一个值"）；或用 `tablist` 仅当真的切换面板内容。**方向键必须能切换**（←→），roving tabindex |
| CAD 注意 | 分段文字要能容纳"透视/正交"这类 2 字中文 → 最小宽度 56px，不要等分；**超过 5 段改用 popup button**（HIG 不鼓励长 segmented） |

### 4.4 Pop-up button / 下拉菜单

| 项 | 规范 |
|---|---|
| 用途 | 从一个有限集合选一个值（单位、精度、材料、版本）；菜单用于命令集合 |
| 尺寸 | 触发器高 24px，左 padding 8，右侧 12px 图标 + 6px；菜单宽 ≥ max(触发器, 160px)，最大 320px |
| 视觉 | 触发器：`bg-surface-2` + `inset 0 0 0 0.5px border-strong` + `shadow-control`；菜单：`mat-popover` + `rounded-menu`(10) + `shadow-popover` + `p-1` |
| 菜单项 | 高 **24px**，`text-body`，左 8 右 8，图标 16px（左侧，`ink-2`），勾选在**右侧**（`✓`，`accent`）—— 勾选在右边是 macOS 的强特征，不要学 Web 惯例放左边 |
| 状态 | 触发器 hover `fill-hover`；打开时 `fill-press` + 箭头旋转 180°（100ms）；菜单项 hover/键盘高亮 `accent` 背景 + 白字；disabled 项 40% 且 `aria-disabled` |
| 深色 | 菜单底 `#2C2C2E` 96%；边框 `rgba(255,255,255,.12)`；hover 高亮 `accent` |
| Tailwind | `data-[state=open]:bg-fill`；菜单 `absolute mt-1 min-w-full rounded-menu bg-surface-2/96 backdrop-blur-popover shadow-popover p-1` |
| a11y | `role="menu"` + `role="menuitemradio"` `aria-checked`；`aria-haspopup="menu"` `aria-expanded`；Esc 关闭并把焦点还给触发器；↑↓ Home End + 首字母跳转 |
| 细节 | 菜单项**必须有 4px 内边距上下的"呼吸"**但行高只有 24 —— 用 `py-1` 撑到 32 视觉；菜单与触发器间距 4px，与窗口边缘 8px |

### 4.5 搜索框

| 项 | 规范 |
|---|---|
| 用途 | 命令面板（⌘K）、特征树过滤、属性搜索 |
| 尺寸 | 高 24px（工具栏内）/ 32px（命令面板）；圆角 `radius-control`；左 8 放 14px 放大镜，右 8 放 ⌘K 提示或清空 × |
| 视觉 | `bg-fill-primary` + 无边框（macOS 搜索框是"凹陷填充"而非描边）；聚焦时 `bg-surface-2` + `inset 0 0 0 0.5px accent` + 3px 焦点环；placeholder `ink-3` |
| 深色 | 填充 `rgba(255,255,255,.10)`；聚焦 `#2C2C2E` + `accent` 边 |
| 状态 | 空态显示快捷键提示（`caption2`）；输入中右侧出现清空按钮（φ14，hover 才显形）；loading 时放大镜换成 spinner（不抖动尺寸） |
| a11y | `<input type="search" role="searchbox">` + `aria-label`；`aria-describedby` 说明范围；**实时过滤要有 `aria-live="polite"` 的结果计数**（"12 个匹配"），否则屏幕阅读器用户不知道过滤生效 |
| 位置 | 分栏布局里放 **trailing 工具栏**（**[二手]** HIG Search：Mail/Notes 惯例）；若搜索只过滤侧边栏则放侧边栏顶部 |

### 4.6 侧边栏（source list，可折叠分组）

| 项 | 规范 |
|---|---|
| 用途 | 工程/装配树、图层、视图、历史特征 —— **层级 ≤ 2 层**（**[HIG Sidebars]** 硬约束） |
| 尺寸 | 宽 220px（可拖 180–320）；行高 28px；缩进 16px/层；图标 16px；分组标题 11px/500 `ink-3`，高 24px |
| 视觉 | 背景 `mat-regular`（唯一允许玻璃的大面积区域）；与内容区之间 **1px `separator`**（不用投影）；选中行 `selection-bg` + 白字（或 `accent` 12% 底 + `accent` 文字，浅一点更 CAD）；hover `fill-hover` |
| 折叠 | 分组标题左侧 `▾`（12px，旋转 90° 展开），点击整行切换；工具栏左侧有 sidebar toggle（`⌃⌘S`） |
| 深色 | `mat-regular` dark 72%；选中 `accent`（dark）背景；**图标保持彩色**（HIG 2026 更新：sidebar 图标默认跟随 accent，但有权重时用固定色，如"装配=蓝/零件=灰"） |
| Tailwind | `w-[220px] shrink-0 bg-surface-1/72 backdrop-blur-regular border-r border-separator overflow-y-auto`；行 `h-row-comfortable flex items-center gap-3 px-4 -mx-2 rounded-control hover:bg-fill-hover aria-selected:bg-selection` |
| a11y | `role="tree"` + `role="treeitem"` `aria-expanded` `aria-level`；↑↓ Home End ←→ 展开收起；**虚拟滚动**（>5k 节点），但保持 `aria-setsize/posinset` |
| 边界 | 侧边栏**底部不放关键操作**（HIG：关键项不要放底部）；自动折叠阈值 = 窗口 < 960px |

### 4.7 Inspector 面板（属性检查器）

| 项 | 规范 |
|---|---|
| 用途 | 编辑选中对象的参数（长度/角度/材料/约束）—— **CAD 的核心工作区** |
| 尺寸 | 宽 280px（240–360）；行高 24px（紧凑 22）；label 列与值列 **1:1.2**；数值框宽 72–96px |
| 视觉 | **不透明** `surface-1`（C2 修正：绝不用玻璃，数字需要稳定对比度）；分组用 hairline 分隔 + 11px caps 标题；数值 `text-num tabular-nums` 右对齐 |
| 状态 | 输入框 normal 透明底 + 0.5px `border-strong`；hover 边框加深；focus `inset 0 0 0 1px accent` + 3px 环；disabled 40% 但**数值保持可读**（用户要读禁用值） |
| 深色 | `surface-1` = `#242426`；输入框 `#2C2C2E`；数字 `ink-1`；单位后缀 `ink-3` |
| Tailwind | `w-[280px] bg-surface-1 border-l border-separator overflow-y-auto`；行 `grid grid-cols-[minmax(0,1fr)_auto] items-center gap-2 h-row` |
| a11y | 每个输入 `<label htmlFor>` 或 `aria-labelledby`；**数值输入用 `<input type="number">`+`inputMode="decimal"`**，但 Enter 提交 / Esc 还原（不依赖表单提交）；校验失败 `aria-invalid` + `aria-describedby` 指向错误文字 |
| 细节 | 数值框**不能有 spinner 箭头**（`appearance-none`），stepper 用独立 ±（见 4.10）；拖动 label 横向即"scrub"改值（Figma/CAD 惯例，成本低收益高） |

### 4.8 Disclosure group

| 项 | 规范 |
|---|---|
| 用途 | inspector 分组折叠、高级选项、图层组 |
| 尺寸 | 标题行 28px；箭头 12px；内容缩进 0（不额外缩进，用 hairline 表达层级） |
| 视觉 | 标题 `text-subhead` 11/500 `ink-3`，hover 变 `ink-1`；箭头 `▸` 旋转 90° 展开 |
| 动效 | 展开/收起：高度动画 **150ms `io-apple`**，内容淡入 100ms；`prefers-reduced-motion` 下直接切换 |
| Tailwind | `<details>`/`<summary>` 可直接用（原生 a11y 免费），样式 `summary:list-none [&::-webkit-details-marker]:hidden` |
| a11y | 优先用 `<details><summary>`（原生语义 + 键盘）；自绘则 `aria-expanded` + `aria-controls` |

### 4.9 表格 / 列表行

| 项 | 规范 |
|---|---|
| 用途 | 特征列表、BOM、测量结果、约束列表 |
| 尺寸 | 表头 24px（`text-subhead` 11/500）；行 **22px**（紧凑）/ 24px（常规）；列 padding 水平 8px；行不画横线（**斑马纹或 hairline 二选一，不要都有**） |
| 视觉 | 表头 `surface-3` + 底部 1px `separator`，`sticky top-0`；行 hover `fill-hover`；选中 `selection-bg`；列分隔只在数值密集表用（`border-r border-separator` 50% 透明） |
| 深色 | `surface-3` = `#3A3A3C`；斑马纹 = `rgba(255,255,255,.02)` |
| Tailwind | `table-fixed w-full text-num`；`thead th sticky top-0 z-10 bg-surface-3 font-medium`；`tbody tr h-row-compact even:bg-fill/40` |
| a11y | 真表格用 `<table>` + `<th scope="col">`；若用虚拟滚动，用 `role="grid"` + `aria-rowcount`/`aria-rowindex`；**排序必须按钮化**（`<button>` 在 th 内 + `aria-sort`） |
| CAD 加成 | 列宽可拖（`resize` 手柄 4px 命中区，hover 变 `col-resize` 光标）；双击分隔线自适应内容；数字列右对齐 + `tabular-nums`（**左对齐的数字表是 CAD 界面最刺眼的问题之一**） |

### 4.10 Slider + Stepper

| 项 | 规范 |
|---|---|
| Slider 尺寸 | 轨道高 4px（**不是** 6–8px），圆角全；thumb φ14（hover 16）；整体行高 24px；轨道 `bg-fill-press`，已填充部分 `accent`，thumb 白 + `shadow-control` + 0.5px 黑边 |
| Stepper | 两枚 20×20 按钮（`−`/`+`）紧贴，圆角 5，中间 1px hairline；图标 12px |
| 状态 | hover：thumb 放大到 16 且轨道变亮；拖动：thumb 18 + 数值实时更新；disabled 40%；focus 环在 thumb 上（3px） |
| 深色 | 轨道 `rgba(255,255,255,.14)`；已填充 `accent` dark；thumb `#F2F2F7` |
| Tailwind | 用原生 `<input type="range">` + `accent-color: var(--accent)`（最省事且 a11y 免费），或自定义 thumb（`[&::-webkit-slider-thumb]:...`） |
| a11y | 原生 range 自带键盘（←→、Home/End、PageUp/Down）；**必须配 `<output>` 或 `aria-valuetext`** 报"12.5 mm"而不是 "12.5"；stepper 按钮 `aria-label="减小 0.5mm"` |
| CAD 关键 | **步长要显式**（0.1/0.5/1mm）；Shift=×10、Alt=×0.1（Esc 还原）；scrub 与数值框必须双向同步；**不要让 slider 成为唯一输入方式**（精确建模靠输入框） |

### 4.11 Toggle switch

| 项 | 规范 |
|---|---|
| 尺寸 | 轨道 32×18（常规）/ 26×15（紧凑）；thumb φ14 / φ11；圆角 full |
| 视觉 | 关：轨道 `fill-press`；开：轨道 `accent`；thumb 白 + `shadow-control`；过渡 150ms `io-apple` |
| 状态 | hover 轨道亮度 +4%；按下 thumb 宽度拉伸 2px（macOS 的"橡皮"手感）；disabled 40%；focus 环在轨道外 3px |
| 深色 | 关 `rgba(255,255,255,.20)`；开 `accent` dark |
| a11y | `role="switch"` `aria-checked`；**整行可点**（label 包裹）；Space/Enter 切换 |
| 注意 | **开关只表达"立即生效的布尔状态"**。需要"点确定才生效"的用 checkbox；三态（开/关/继承）不要用 switch |

### 4.12 Sheet / 模态对话框

| 项 | 规范 |
|---|---|
| 尺寸 | 对话框宽 400–480px（max 560）；sheet 宽 480–640，从窗口顶部下滑/右侧滑入；圆角 `sheet` 16（sheet）/ `panel` 12（对话框）；内边距 20px |
| 视觉 | `mat-chrome` 实色（**模态不做玻璃**，会与背景视口争视觉）；遮罩 `rgba(0,0,0,.35)`；有 `shadow-panel` |
| 按钮区 | 右下：取消（secondary，左）+ 主操作（`accent` 背景，右）；**主按钮不是 destructive**（**[HIG Buttons]**）；返回键 = 主操作 |
| 动效 | 进入 200ms `io-apple`（scale .96→1 + opacity），退出 150ms；遮罩 150ms 淡入 |
| a11y | `role="dialog" aria-modal="true"` + `aria-labelledby`；打开时焦点入内并**聚焦首个可交互元素**；Tab 循环；Esc 关闭；关闭后焦点还原到触发器；`inert` 背景 |
| CAD 注意 | 参数对话框**不要居中遮住视口** —— 用右侧 sheet，让用户能边看模型边改值（这是与消费级 App 的关键差异） |

### 4.13 Popover

| 项 | 规范 |
|---|---|
| 尺寸 | 宽 240–360；内边距 12；圆角 `menu` 10；箭头 8×6 |
| 视觉 | `mat-popover` + `shadow-popover` + `inset 0 0 0 0.5px separator` |
| 行为 | 一次只开一个；点外部关闭；Esc 关闭；**关闭时自动保存**（**[二手]** HIG Popovers）；位置翻转避免出界（flip + shift，8px 边距） |
| 动效 | 150ms：从触发器方向 scale 0.96→1 + fade（origin = 触发器锚点） |
| a11y | `role="dialog"`（有交互）/ `role="tooltip"`（纯信息）；焦点管理同模态但不 trap（非模态 popover 允许 Tab 逃出并关闭） |

### 4.14 Context menu（右键菜单）

| 项 | 规范 |
|---|---|
| 视觉 | 同 §4.4 菜单；`shadow-popover`；首项与分隔线间距 4px；**图标列对齐**（有图标则全部有，无则全无） |
| 内容 | 只放与"被右键对象"相关的命令；`⌫ 删除` 用 destructive 红；快捷键右对齐 `caption2` `ink-3` |
| 行为 | 右键位置为锚点（不是鼠标中心）；屏幕边缘翻转；Esc/点外关闭；**关闭后焦点回到被右键元素** |
| a11y | `role="menu"`；`contextmenu` 事件 + 键盘 `Shift+F10` / 菜单键必须能打开（CAD 用户重度键盘） |
| 细节 | 分隔线（`<hr>` → `role="separator"`）只在**语义组不同**时用，不要每 2 项来一条 |

### 4.15 Tooltip（含快捷键显示）

| 项 | 规范 |
|---|---|
| 尺寸 | 最大宽 240；内边距 4–6；圆角 6；`text-caption`(11/13)；延迟 **400ms** 显示，100ms 隐藏（**[实测]** macOS 约 0.4–0.5s） |
| 内容格式 | `直线工具` + 右侧 `L`（快捷键用 `caption2`，`ink-3`，1–2 个键位用 `<kbd>` 样式：`bg-fill-primary rounded px-1`） |
| 视觉 | `mat-popover`（96% 实色）+ `shadow-popover`；深色 `#2C2C2E`；无箭头（macOS 原生 tooltip 无箭头） |
| 行为 | 移动即消失；按住鼠标不显示；**disabled 控件不显示 tooltip**（可显示"为什么禁用"） |
| a11y | 不用 `title` 属性（不可控、a11y 差）；`aria-describedby` 指向 tooltip 节点；**快捷键同时写进 `aria-keyshortcuts`** |
| 禁止 | 用 tooltip 承载**唯一**信息（tooltip 不是内容载体）；tooltip 里放按钮 |

### 4.16 Toast / 通知

| 项 | 规范 |
|---|---|
| 尺寸 | 宽 280–360，高自适应；右下角（状态栏上方）16px 边距；圆角 `card` 12；内边距 12；图标 16 |
| 视觉 | `mat-chrome` 实色 + `shadow-popover`；左侧状态图标（绿✓/红!/黄!）；标题 `body-em`，正文 `footnote` `ink-2` |
| 行为 | 4s 自动消失（**可 hover 暂停**）；最多同时 3 条，超出排队；可手动关闭（×，20px 命中 28） |
| 深色 | `#2C2C2E` 实色；边框 `rgba(255,255,255,.12)` |
| a11y | 容器 `role="status" aria-live="polite"`；**错误用 `role="alert" aria-live="assertive"`**；不要用 toast 承载需要操作的信息（那用对话框） |
| CAD | 布尔/重建完成用 toast；**失败必须可展开看详情**（失败原因往往 3 行以上）→ toast 内 `details` 或"查看日志"按钮 |

### 4.17 进度指示

| 类型 | 规范 |
|---|---|
| **确定性**（重建特征树 12/40） | 细条 3px 高，`accent`，圆角 full；或环形 φ16 / φ32 在按钮内；配 `caption` 文字"12 / 40" |
| **不确定性** | 滑块横扫，周期 1.2s `cubic-bezier(.4,0,.2,1)`；**不要用旋转的整圈 spinner 占大面积** |
| 位置 | 就地（按钮内/行内）优先；全局进度放**状态栏右侧**，不要浮层遮视口 |
| 深色 | 轨道 `rgba(255,255,255,.14)`，进度 `accent` |
| a11y | `role="progressbar"` `aria-valuenow/min/max`；不确定态**省略 `aria-valuenow`** + `aria-busy="true"`；超过 1s 才显示（**<1s 不闪**，避免闪烁焦虑） |
| CAD | 长时间运算（>3s）必须可取消（`aria-label="取消重建"`），取消后状态可回滚 |

### 4.18 状态栏

| 项 | 规范 |
|---|---|
| 尺寸 | 高 22px，`text-caption`(11/13)；左右 padding 8；底部固定 `sticky bottom-0` |
| 内容 | **只放非关键信息**（**[HIG Layout/Windows]**）：坐标、单位、选中数、网格状态、后台任务进度；**绝不放关键操作按钮**（窗口可能被拖出屏幕底部） |
| 视觉 | `bg-surface-1` + 顶部 1px `separator`；文字 `ink-2`；数字 `tabular-nums`；分隔用 `·` 或 1px 竖线，不要边框 |
| 深色 | `#242426`；文字 `ink-2` |
| a11y | `<footer role="contentinfo">`；坐标变化用 `aria-live="off"`（高频更新会刷屏屏幕阅读器），选中数用 `polite` |

---

## 5. 材质与层次：可直接复制的 CSS

### 5.1 三套材质（玻璃侧栏 / 内容底 / 浮动工具栏）

```css
/* ---------- A. 玻璃侧边栏（mat-regular） ---------- */
.sidebar-glass {
  background: light-dark(rgb(248 248 250 / 0.72), rgb(28 28 30 / 0.72));
  -webkit-backdrop-filter: blur(24px) saturate(180%);
          backdrop-filter: blur(24px) saturate(180%);
  border-right: 1px solid var(--separator);
  box-shadow: 1px 0 0 0 rgb(0 0 0 / 0.03);        /* 极轻的"离页"感 */
}
/* 玻璃内的文字必须自带底衬，不靠 blur 撑对比 */
.sidebar-glass .row-label {
  background: color-mix(in srgb, var(--surface-1) 82%, transparent);
  border-radius: 4px;
  padding-inline: 2px;
}

/* ---------- B. 内容区底（mat-chrome / 绝不玻璃） ---------- */
.content-surface {
  background: var(--surface-1);
  /* 视口容器额外加深 + 内阴影，让 3D 画面有"嵌在台面里"的感觉 */
}
.viewport-well {
  background: var(--surface-canvas);
  box-shadow: inset 0 0 0 1px var(--separator), inset 0 2px 8px rgb(0 0 0 / 0.18);
  border-radius: var(--radius-panel);
}

/* ---------- C. 浮动工具栏（mat-thin，漂在视口上） ---------- */
.toolbar-float {
  background: light-dark(rgb(252 252 253 / 0.62), rgb(36 36 38 / 0.58));
  -webkit-backdrop-filter: blur(18px) saturate(170%);
          backdrop-filter: blur(18px) saturate(170%);
  border: 1px solid rgb(255 255 255 / 0.14);        /* 顶部高光边，暗色模式更明显 */
  border-bottom-color: rgb(0 0 0 / 0.16);
  border-radius: var(--radius-panel);
  box-shadow:
    0 0 0 0.5px rgb(0 0 0 / 0.10),
    0 4px 16px -4px rgb(0 0 0 / 0.20),
    0 12px 40px -12px rgb(0 0 0 / 0.28);
}

/* ---------- D. hairline 分隔（不占布局） ---------- */
.hairline-t { box-shadow: inset 0 1px 0 0 var(--separator); }
.hairline-b { box-shadow: inset 0 -1px 0 0 var(--separator); }
.hairline-l { box-shadow: inset 1px 0 0 0 var(--separator); }

/* ---------- E. 滚动边缘效果（近似 scrollEdgeEffectStyle: hard） ---------- */
/* 用 mask 让内容"渐隐"到工具栏下，替代 hard divider */
.scroll-under-chrome {
  --fade: 20px;
  mask-image: linear-gradient(to bottom,
              transparent 0, #000 var(--fade),
              #000 calc(100% - var(--fade)), transparent 100%);
  mask-composite: intersect;
}
/* 需要"不模糊但压暗"的 hard 版：在滚动容器顶部垫一层渐变 scrim（不参与合成） */
.scroll-edge-hard::before {
  content: ""; position: sticky; top: 0; display: block; height: 12px;
  background: linear-gradient(to bottom, var(--surface-1), transparent);
  pointer-events: none;
}
```

**关键差异**：Apple 的 `scrollEdgeEffect` 是"模糊 + 降透明度"，Web 上对**滚动中的高频率重绘区域**做 `mask-image` 比 `backdrop-filter` 便宜得多（mask 走 GPU，不需要重采样背景）。**所以滚动容器优先用 mask，只有固定在边缘的 chrome 才用 blur。**

### 5.2 背景"深度"叠加规则（不要靠堆阴影）

层次用 **4 层**表达，每层只做一件事：

| 层 | 手段 | 值 |
|---|---|---|
| L0 画布 | 底色 | `--surface-canvas` |
| L1 面板 | 底色差 + 1px hairline | `--surface-1` + `separator` |
| L2 卡片 | 底色再亮 + `shadow-control` | `--surface-2` + 0.5px 描边 |
| L3 浮层 | 半透明 + blur + `shadow-panel` | `mat-regular`/`mat-popover` |

**禁止**：L1 面板再叠大阴影（会浮起来变成 L3）；L3 再叠第二个 blur。

### 5.3 性能代价与降级策略（**本轮最重要的一节**）

#### 代价来自哪里（一手证据）

- **[W3C csswg-drafts #13997]**（[链接](https://github.com/w3c/csswg-drafts/issues/13997)）：浏览器报 `backdrop-filter` / `filter` 模糊性能问题时，"css blurs are so expensive because they are calculated as a **gaussian blur**"；**Chrome 在动画中每遇到一个新的模糊半径就编译一个新 shader**。这解释了"动画中改 blur 半径"是最坏情况 —— 我们的动效里**绝不能动 blur 值**。
- **[实测/工程记录]** 有一个真实案例（[BootBlock/Gubbins commit c59f38d](https://github.com/BootBlock/Gubbins/commit/c59f38d56bb8d045a3e084277a321d6732692a92)）：`backdrop-filter` 让元素提升为合成层，并在**背景变化时重新读取其后像素**；当背景里有一个动画 canvas 时，"一个本来只栅格化一次并缓存的模糊，变成了每张卡片每帧一次 24px 全量模糊，屏幕 10 张卡片就是 10 次"。**这与我们的场景完全同构**：`Viewport3D` 就是那个动画 canvas。
- **合成层副作用**：祖先上有 `opacity < 1` / `filter` / `mask` / `clip-path` / `will-change: opacity` 时，`backdrop-filter` 可能**直接失效**（DevTools 中显示删除线），或采样到错误的背景。

#### 我们的三条量化预算（**[本文]**，按 1440×900 视口估算）

| 约束 | 值 | 理由 |
|---|---|---|
| 同时可见的 blur 面数量 | **≤ 3** | 每面一次全屏读回 + 高斯卷积；3 面在集显上已接近 16.6ms 预算的一半 |
| 单面 blur 半径 | **≤ 24px** | 半径翻倍，采样/纹理成本约 ×4 |
| blur 总面积 | **≤ 视口 25%** | 侧边栏 220px + 工具栏 40px 已 ≈ 22%，再大就要重估 |
| 动画期间 | **禁止 blur**（见下） | 改 blur 半径会重编译 shader |

#### 降级策略：`data-quality` 三档 + 交互锁

```css
/* 1) 默认：中等质量（玻璃可见但半径保守） */
:root { --blur-regular: 24px; --blur-thin: 18px; }

/* 2) 低质量档：blur 归零，改为高不透明度实色（视觉仍有层次） */
:root[data-quality="low"] {
  --blur-regular: 0px; --blur-thin: 0px;
  --mat-alpha-regular: 0.96; --mat-alpha-thin: 0.94;
}
:root[data-quality="low"] .sidebar-glass,
:root[data-quality="low"] .toolbar-float {
  -webkit-backdrop-filter: none; backdrop-filter: none;
  background: light-dark(rgb(248 248 250 / .96), rgb(28 28 30 / .96));
}

/* 3) 交互锁：相机轨道 / 拖拽 / 动画期间临时关掉 blur（最有效的一条） */
:root[data-interacting="true"] .toolbar-float,
:root[data-interacting="true"] .sidebar-glass {
  -webkit-backdrop-filter: none; backdrop-filter: none;
  transition: background-color 80ms linear;   /* 只淡入实色，不动 blur */
}
```

```tsx
// Viewport3D：pointerdown 时锁、静止 250ms 后解锁（演示意图，不改现有文件）
useEffect(() => {
  const root = document.documentElement;
  let timer: number | undefined;
  const lock = () => { root.dataset.interacting = "true"; clearTimeout(timer); };
  const unlock = () => { timer = window.setTimeout(() => { delete root.dataset.interacting; }, 250); };
  const el = mountRef.current!;
  el.addEventListener("pointerdown", lock);
  window.addEventListener("pointerup", unlock);
  return () => { el.removeEventListener("pointerdown", lock); window.removeEventListener("pointerup", unlock); };
}, []);
```

**自适应探测**（可选，一次性）：
```ts
// 用一次真实渲染判断是否够快；慢就永久降到 low
const supportsBlur = CSS.supports("backdrop-filter", "blur(1px)");
const cores = navigator.hardwareConcurrency ?? 4;
document.documentElement.dataset.quality = supportsBlur && cores >= 8 ? "high" : "low";
```
> 不建议用 `navigator.deviceMemory`/WebGL renderer 做复杂判定 —— 收益低、误判高。用"核数 + `CSS.supports`" 两档就够。

#### 明确**做不到/不划算**的（写进实现说明，避免返工）

| 能力 | 结论 | 备选 |
|---|---|---|
| Liquid Glass 的**折射/透镜**（边缘弯折背景） | **不做**。SVG `feDisplacementMap` 可行但每帧采样，叠在 WebGL 视口上必然掉帧 | 用"顶部高光边（`rgb(255 255 255/.14)`）+ 内阴影"伪造厚度 |
| 真实 **vibrancy**（与背后内容混色） | **近似**：`color-mix(in srgb, 当前色 70%, transparent)` + `saturate(180%)` | 文字一律给底衬（§5.1 A） |
| **窗口投影**（真实 macOS 窗口外阴影） | 做不到（无桌面合成权限） | 自绘外框时才做（Tauri 阶段） |
| **NSVisualEffectView "behind window"**（采样桌面壁纸） | 做不到 | 顶部条用页面底色近似 |
| **scroll edge effect** 的原生模糊 | 用 `mask-image` 渐隐近似（更便宜） | §5.1 E |
| **动态壁纸/材质随内容明暗翻转**（small glass flip） | 不做。会与 3D 视口平均亮度冲突 | 固定主题（默认深色） |

---

## 6. 动效

### 6.1 时长与曲线（三档就够，别做第五种）

| token | 时长 | 曲线 | 用途 |
|---|---|---|---|
| `--dur-fast` | **100ms** | `cubic-bezier(0.25, 1, 0.5, 1)`（out-apple） | hover/按下、箭头旋转、颜色过渡 |
| `--dur-base` | **150ms** | `cubic-bezier(0.32, 0.72, 0, 1)`（io-apple） | 菜单/popover 开合、disclosure 展开、toggle |
| `--dur-slow` | **200ms** | `cubic-bezier(0.32, 0.72, 0, 1)` | sheet/对话框进入、侧边栏折叠 |
| `--dur-exit` | **80–120ms** | `cubic-bezier(0.4, 0, 1, 1)` | **退出一律比进入快**（Apple 惯例） |

### 6.2 Spring 参数（给 CSS 的近似）

Apple 的 spring 预设（**[HIG/Apple Docs]** `Animation.smooth(duration:extraBounce:)` 默认 `duration = 0.5`，smooth = 无回弹；`snappy`/`bouncy` 同默认 0.5 秒、bouncy 的 `extraBounce ≈ 0.3`）。物理参数口径是 `response`（≈时长）+ `dampingFraction`：

| 语义 | response | dampingFraction | CSS 近似 |
|---|---|---|---|
| **smooth**（布局/展开，无过冲） | 0.5s | 1.0（临界阻尼） | `cubic-bezier(0.32, 0.72, 0, 1)` |
| **snappy**（弹出/切换，微过冲） | 0.5s | ~0.85 | `cubic-bezier(0.34, 1.28, 0.64, 1)`（≈2% 过冲） |
| **bouncy**（仅"完成/落下"这类一次性反馈） | 0.5s | ~0.7 | `cubic-bezier(0.34, 1.56, 0.64, 1)`（≈6% 过冲） |

需要几何级精确时用 `linear()`（Chromium 支持），从 spring 采样 15–20 个点写入，但**本项目的差异肉眼不可辨，不建议为它增加维护成本**。

### 6.3 哪些该有动效 / 哪些不该

**该有**（全部 ≤200ms）：
- 菜单/popover **从触发器原点**展开（`transform-origin` = 锚点）——**[WWDC25 219]** 呈现必须"源自其触发控件"；
- 侧边栏折叠（宽度 200ms，内容 opacity 100ms 跟随）；
- disclosure 展开（高度 auto → 用 `grid-template-rows: 0fr→1fr` 技巧，150ms）；
- toggle thumb 位移、segmented 滑块迁移；
- 面板"滑入"（浮出 inspector 从右侧 12px + fade，200ms）；
- 进度条（唯一允许持续运动的元素）。

**不该有**：
- ❌ 视口里的任何 UI 动效（相机、网格、选择高亮一律即时）；
- ❌ hover 时"放大/浮动/阴影变大"（消费级 App 味道，且 CAD 里 hover 极其频繁）；
- ❌ 列表行进入动画（虚拟滚动会抖动）；
- ❌ 页面切换的整屏转场（桌面 App 没有页面）；
- ❌ 任何 >250ms 的动效；
- ❌ **动画 `backdrop-filter` 的半径**（会重编译 shader，§5.3）；
- ❌ 用动效承载**唯一状态信息**（**[HIG Motion]** 动效不能是唯一信息载体）。

### 6.4 reduced-motion 处理（必须有，且不是"关掉全部"）

```css
@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after {
    animation-duration: 0.01ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.01ms !important;
    scroll-behavior: auto !important;
  }
  /* 位移类动效改为纯透明度变化 */
  .sheet-enter, .panel-slide { transform: none !important; }
  /* 进度指示仍是"必要的持续运动"，保留但降低幅度 */
  .progress-indeterminate { animation-duration: 2s; }
}
```
另外：`data-reduced-motion` 由设置项也能强制开启（用户可能在 CAD 里手动关动效）。

---

## 7. 禁止事项（按"踩了就返工"排序）

| # | 禁止 | 为什么 | 正确做法 |
|---|---|---|---|
| 1 | **在 `--app` 里伪造红绿灯/标题栏** | 原生标题栏已在，双层假窗；无拖拽区 | §4.1：接受原生，或换 Tauri 后真做 |
| 2 | **处处毛玻璃**（内容区、inspector、表格都上 blur） | 违反 HIG 两层模型；每帧采样成本；数字可读性下降 | §2.1 R1/R2；只有 3 个面允许 |
| 3 | **animation 里改 `backdrop-filter` 半径** | Chrome 每遇新半径重编译 shader | 只动 background-color/opacity |
| 4 | **正文 <10px / 次要文字 <11px 且对比度不足** | HIG 硬线 10pt；CAD 数据要读 8 小时 | §3.2；`ink-3` 只用于非关键，关键值必须 `ink-1` |
| 5 | **把 Control Center / 小组件风格带进工业软件** | 大圆角卡片 + 彩色图标 + 大量留白 = 密度灾难（[二手] "Menus optimize the first screenshot at the expense of the thousandth interaction"） | 密度优先；彩色只用于状态 |
| 6 | **胶囊按钮做大范围常规操作** | capsule 是 standout 动作的专利（**[二手]** WWDC25 356） | 只给唯一的 prominent 动作 |
| 7 | **用 `tracking-tight/wide` 预设代替 HIG 字距表** | 数值不对，一眼假 | §3.2.2 显式 letterSpacing |
| 8 | **禁用状态下把控件做成"灰色实心按钮"** | 看起来可点，误点率高 | 40% 透明 + `ink-4` 文字 |
| 9 | **hover 才出现的唯一操作入口** | 键盘用户/触屏够不到 | 常显 or `focus-within` 同时出现 |
| 10 | **数字左对齐 / 非 tabular-nums** | CAD 界面最刺眼的排版错误 | 右对齐 + `tabular-nums` |
| 11 | **用 emoji 当图标 / 图标风格混用（lucide + 别的）** | 笔画粗细和网格不一致 | 只用 lucide，`size/strokeWidth` 查表（§3.7） |
| 12 | **用 tooltip 承载唯一信息、tooltip 里放按钮** | 不可发现、不可点 | tooltip 只做"命名+快捷键" |
| 13 | **模态遮住整个视口改参数** | CAD 必须边看边改 | 右侧 sheet / 浮动 inspector |
| 14 | **删掉系统滚动条 / 自定义细滚动条太细** | Mac 用户依赖滚动条位置判断长文档 | 保留原生或 ≥8px 命中区的 overlay scrollbar |
| 15 | **纯品种灰（#808080 系）做界面色** | 观感"脏"，与 Apple 冷调中性色冲突 | §3.1.2 冷调灰阶 |

---

## 8. 该抄 / 该改 / 不该抄

### 8.1 该抄（Apple 做对了，照搬不收利息）

| 项 | 来源 | 抄什么 |
|---|---|---|
| **两层模型** | [HIG Materials] | 功能层玻璃 / 内容层不透明。这是整套视觉的骨架 |
| **语义色 + `light-dark()`** | [HIG Color] | 不用 hex 硬编码，颜色按角色命名 |
| **13/16 正文 + 字距表** | [HIG Typography] | 最省力的"像 macOS"开关 |
| **concentric 圆角** | [WWDC25 310/356] | `r_inner = r_outer − gap`，一条公式替代一堆魔数 |
| **命中区 ≥28×28（≥20×20）** | [二手 HIG Accessibility] | 视觉可以小，命中不能小 |
| **菜单勾选在右侧、图标单色、≤3 组** | [HIG Toolbars/Menus] | 结构清晰，密度不靠缩小字号 |
| **呈现源自触发控件** | [WWDC25 219] | popover 从按钮原点展开 |
| **进快退慢** | [HIG Motion] | 入场 200ms / 退场 100ms |
| **一视图一 prominent** | [HIG Buttons] | 主操作唯一，避免"全是重点" |
| **状态栏只放非关键信息** | [HIG Layout] | 窗口可能被拖出屏幕 |

### 8.2 该改（Apple 的答案不适用于 CAD，要有意识偏离并写进规范）

| 项 | Apple 默认 | CAD 改成 | 依据 |
|---|---|---|---|
| **inspector 材质** | edge-to-edge glass | **不透明实色** | 数字/表格需要稳定对比度；玻璃会降低可读性；面积预算 |
| **控件/行高** | regular 22–24pt、行 28–44 | 控件 24、**表格行 22**、菜单 24 | 密度（C1）；Apple 自己的实用工具也用 small control size |
| **侧边栏宽度** | 可到 260–320 | **220px 上限**（可拖 180–320） | 视口是主工作区，"the canvas is not background" |
| **玻璃面积** | 侧边栏+工具栏+inspector | 只 2 个面 | §5.3 性能预算 |
| **动效** | spring 到处用 | 只 100/150/200 + 视口零动效 | C3；用户每秒 orbit |
| **模态** | 居中对话框 | **右侧 sheet**（不遮视口） | 边看边改参数 |
| **图标颜色** | sidebar 图标跟 accent | 按**语义**给固定色（装配/零件/曲面/参考） | 工业场景颜色即信息，固定色>统一色 |
| **字号阶梯** | 12 档全用 | 只用 8 档（10/11/12/13/15/17/22/26） | 层级用字重+颜色，减少视觉噪音 |
| **窗口圆角 26px** | 26 | 自绘时 12（面板）即可，26 只给窗口外框 | 26px 的圆角在密集 UI 里会"吃掉"可点区域 |

### 8.3 不该抄（抄了就是错的）

| 项 | 为什么不能抄 |
|---|---|
| **Liquid Glass 的折射/透镜动效** | 需每帧采样背景 + 位移贴图，叠在 WebGL 视口上必然掉帧（§5.3） |
| **`--app` 里自绘红绿灯** | 双层标题栏 + 无拖拽区 = 交互谎言（§4.1） |
| **透明侧边栏 + 3D 视口同时可见**（26 的"floating inset sidebar"） | 26 的浮岛侧边栏依赖系统级模糊与 vista；Web 版实现 = 每帧全屏读回。**该抄"层级"，不该抄"实时光学"** |
| **macOS 27 的"sidebar 颜色随 accent 变"** | 会让"装配蓝/零件灰"这类语义色被用户 accent 覆盖 → 信息丢失 |
| **全屏统一玻璃 / 半透明 inspector** | 层级反而不见（Hierarchy through depth 的反例） |
| **控制中心式小组件面板** | 消费级信息密度，与 CAD 参数表的需求相反 |
| **`.bouncy` spring** | 工业软件里过冲会让精确点击/拖拽产生"过冲错觉" |
| **强制 SF Pro（打包字体）** | 违反离线约束 + 授权风险；系统栈已足够 |
| **Dynamic Type / 大幅字号缩放** | macOS 本身不支持 Dynamic Type（**[HIG Typography]**），Web 里做会破坏 22px 密度网格 |

---

## 9. 落地路径与迁移映射

### 9.1 迁移映射（`bg-slate-*` → 语义 token）

| 现状类 | 出现次数 | 替换为 | 说明 |
|---|---|---|---|
| `bg-slate-950` (body) | 6 | `bg-canvas` | 页面底 |
| `bg-slate-900` | 10 | `bg-surface-1` | 面板底 |
| `bg-slate-800` | 16 | `bg-surface-2` / `bg-fill` | 卡片/控件填充（按语义二选一） |
| `bg-slate-700` | 8 | `bg-fill-hover` / `bg-surface-3` | hover 或凹陷 |
| `text-slate-100` | 2 | `text-ink` | 主文字 |
| `text-slate-200` | 10 | `text-ink` 或 `text-ink-2` | 按层级 |
| `text-slate-300` | 12 | `text-ink-2` | 次要文字 |
| `text-slate-400` | 6 | `text-ink-3` | 三级/单位后缀 |
| `selection:bg-cyan-500/30` | 1 | `selection:bg-selection/30` | 选中色改为系统蓝 |
| — | — | **新增** `text-ink-4` 用于 disabled | 现有代码没有 disabled 语义 |

> 迁移顺序建议：**先 token（CSS 变量 + tailwind extend）→ 再 `index.css` 全局 reset（字体/数字/滚动条/焦点）→ 再逐组件替换类名 → 最后才做玻璃与动效**。前两步完成就能看到 60% 的观感提升，且不引入性能风险。

### 9.2 中文微调（Windows 上必做）

- 中文在 `13px` 下比西文视觉更小：`zh` 语境下正文升到 **13.5–14px** 或给中文容器加 `font-size: 13px; letter-spacing: 0.01em`（字距比放大字号更安全，不影响行盒）。
- 数字/单位保持 `tabular-nums` + 西文字体（不要被中文字体接管）。
- 行高对中文要略松：`body` 中文场景 `line-height: 18px`（+2px），否则密集中文（特征树名称）会挤。

### 9.3 验收清单（可直接变成测试）

1. `grep -r "backdrop-blur" src/` 的结果只出现在 `components/chrome/` 与 `components/overlay/` 两个目录；
2. 任意 `[data-layer="content"]` 子树内 `getComputedStyle(el).backdropFilter === "none"`；
3. 所有 `font-size` 值 ∈ {10,11,12,13,15,17,22,26}；所有 `letter-spacing` ∈ §3.2.2 表；
4. 所有交互控件 `getBoundingClientRect().height ∈ {20,22,24,28,32}`；
5. 所有 `border-radius` ∈ §3.4 表，且贴边元素的圆角满足 `outer − gap`；
6. 深色/浅色下用 axe 跑对比度，0 个 <4.5:1（正文）/<3:1（图标）；
7. `prefers-reduced-motion` 下无 `transform` 过渡；
8. 相机拖拽 5 秒内，DevTools Performance 无 `RasterizeBackdropFilter` 长任务（>4ms）；
9. Tab 走查：焦点可到达每个交互元素，焦点环可见（2–3px，非 `outline:none` 无替代）；
10. `aria-*` 检查：switch/tree/tablist/menu/progressbar 五类有正确 role。

---

## 10. 参考链接清单（均真实访问或检索获得）

### Apple 一手资料（本次直接抓取 `.md` 版本，2026-12）
- Materials — https://developer.apple.com/design/human-interface-guidelines/materials
- Color（含 2025 统一系统色 RGB 表）— https://developer.apple.com/design/human-interface-guidelines/color
- Typography（含 macOS 13pt/10pt 与 tracking 表）— https://developer.apple.com/design/human-interface-guidelines/typography
- Layout — https://developer.apple.com/design/human-interface-guidelines/layout
- Buttons — https://developer.apple.com/design/human-interface-guidelines/buttons
- Toolbars — https://developer.apple.com/design/human-interface-guidelines/toolbars
- `Animation.smooth(duration:extraBounce:)`（spring 预设默认 0.5s）— https://developer.apple.com/documentation/swiftui/animation/smooth(duration:extrabounce:)
- `Animation.snappy(duration:extraBounce:)` — https://developer.apple.com/documentation/swiftui/animation/snappy(duration:extrabounce:)
- 以下页面本次**未直接抓取**，内容经二手整理引用（标注 [二手]）：sidebars / lists-and-tables / windows / search-fields / menus / popovers / motion / accessibility / sf-symbols
  - https://developer.apple.com/design/human-interface-guidelines/sidebars
  - https://developer.apple.com/design/human-interface-guidelines/lists-and-tables
  - https://developer.apple.com/design/human-interface-guidelines/menus

### WWDC sessions
- WWDC25 219 Meet Liquid Glass — https://developer.apple.com/videos/play/wwdc2025/219/
- WWDC25 356 Get to know the new design system — https://developer.apple.com/videos/play/wwdc2025/356/
- WWDC25 323 Build a SwiftUI app with the new design — https://developer.apple.com/videos/play/wwdc2025/323/
- WWDC25 310 Build an AppKit app with the new design — https://developer.apple.com/videos/play/wwdc2025/310/
- WWDC25 256 What's new in SwiftUI — https://developer.apple.com/videos/play/wwdc2025/256/
- WWDC26 269 What's new in SwiftUI — https://developer.apple.com/videos/play/wwdc2026/269/
- WWDC26 289 Modernize your AppKit app — https://developer.apple.com/videos/play/wwdc2026/289/
- WWDC26 292 Design intuitive search experiences — https://developer.apple.com/videos/play/wwdc2026/292/

### 尺寸/实测类
- macOS 26 窗口圆角实测（26.5：Calculator 26pt / Chrome 20 / TextEdit·Telegram 16 / Word 12；超椭圆指数 2.5）— https://dev.to/abbos29/my-desktop-snow-was-floating-off-window-corners-macos-26-rounds-every-window-differently-1663
- Zed 关于 Tahoe 26pt 圆角的讨论 — https://github.com/zed-industries/zed/discussions/38233
- macOS 常规控件高度 22dp（Sequoia 实测；small 19 / mini 16）— https://docs.rs/teksilo-theme-macos/0.13.1/teksilo_theme_macos/shape/constant.MACOS_CONTROL_HEIGHT.html
- macOS pop-up button 原生高度 24pt + controlSize 分档（mini<18 / small<22 / regular<28 / large≥28 / extraLarge≥40，macOS 26+）— https://pub.dev/documentation/cupertino_native_better/latest/components_pop_up_button/CNPopUpButton/height.html

### 性能（模糊代价）
- W3C CSSWG #13997 "Support fast simple css blurs"：blur 是高斯卷积；Chrome 动画中每个新半径编译新 shader — https://github.com/w3c/csswg-drafts/issues/13997
- 真实案例：`backdrop-filter` 背景里有动画 canvas → 每帧全量模糊（与 WebGL 视口同构）— https://github.com/BootBlock/Gubbins/commit/c59f38d56bb8d045a3e084277a321d6732692a92
- CSS Backdrop-Filter Performance in 2026（工程实践总结）— https://www.maviklabs.com/blog/performance-with-backdrop-filter-2026/
- ESLint 插件 `no-backdrop-blur`（把"禁止随手用 blur"变成 lint 规则，可借鉴思路）— https://www.npmjs.com/package/eslint-plugin-no-backdrop-blur

### 设计系统参照（CAD 语境）
- text-to-cad `design-system.md`：桌面 28px 控件 / 22–24px 行 / 11-12-13 三级字号 / 4-8-16 间距 / 一个 brand 只用于状态 —— 与本文结论高度一致，可直接当二次校验 — https://raw.githubusercontent.com/earthtojake/text-to-cad/95b75d115f4df05d444c4db7a95de53ac5b5f7aa/packages/ui/docs/design-system.md
- Professional Tools Should Stop Chasing Consumer-App Simplicity（密度立场）— https://ginexys.com/blog/posts/professional-tools-should-not-chase-consumer-simplicity-hottake/
- macOS 26 / 27 设计变更综述（Tahoe + Golden Gate，含 HIG 原文摘录，本文多处二手引用来源）— https://github.com/RohiRIK/SummonOS/blob/05ae46e0ff6e893b1afce3f5b1ae84c44bc0cafd/docs/research/2026-10-18-mac-gui-design/02-hig-tahoe-golden-gate.md

---

## 11. 未验证 / 风险清单（交给实现者复核）

| # | 事项 | 影响 | 验证方式 |
|---|---|---|---|
| 1 | Windows `--app` 是否真的带原生标题栏 | 若**不带**，`§4.1 不做红绿灯` 的结论可放宽（但仍无拖拽区） | 启动一次，截图看标题栏 |
| 2 | `corner-shape: squircle` 在本机 Chrome 158 的行为 | 26px 窗口圆角的观感 | DevTools 试写一行；不支持则退回 `border-radius` |
| 3 | `light-dark()` 在 `data-theme` 手动切主题下是否可靠 | token 是否需要写两份 | 写 demo 验证；不可靠则退化成 `[data-theme=dark] { --x: ... }` 双写（成本可接受） |
| 4 | 28×28 命中区 vs 22px 行高的冲突 | 表格行内动作点击不准 | 用 `::after` 撑命中区（不撑布局）；实测指针可达性 |
| 5 | 3D 视口上 `backdrop-filter` 的实际掉帧幅度 | 是否需要默认 `data-quality="low"` | 在 60fps 相机轨道场景下读 `performance` 帧耗时；≥16.6ms 则默认关 blur |
| 6 | HIG 官方未公布 macOS 灰阶 hex | 灰阶需按观感调 | §3.1.2 的值为起点，在真机 macOS 截图旁对比调整 |
| 7 | Tahoe **inspector 到底是不是全玻璃** | 影响 C2 偏离的表述强度 | 若 Apple 自己的 inspector 实为玻璃，本文的"该改"仍成立（理由变为性能+密度，而非违反 HIG） |
| 8 | Tailwind 3.4 是否支持 `fontSize` 里带 `fontWeight` | config 直接粘可能报错 | 若不支持，把 `fontWeight` 移到各自的 `.text-body` 工具类里 |

---

*本报告只做调研与规范，未修改任何代码。唯一产出文件：`docs/evidence/gui_research/02_macos_design_language.md`。*
