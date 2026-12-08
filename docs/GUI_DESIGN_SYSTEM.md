# AETHER-CAD 设计系统（Phase 17 · GUI 深度重构）

> 本文是 `apps/workbench-ui` 的唯一视觉/交互规范真源。
> 研究依据：`docs/evidence/gui_research/02_macos_design_language.md`（macOS HIG/Liquid Glass 语义 + CAD 修正）、
> `03_industrial_cad_ux_patterns.md`（工业 CAD 范式）、`docs/GUI_OVERHAUL_PLAN.md`（决策 D-050）。

---

## 1. 三条纲

1. **两层模型**：功能层（工具栏、侧栏、浮层）可用半透明材质；内容层（视口、检查器数字、表格）必须不透明。
2. **工业密度**：不是消费级 App。控件高 24（紧凑 22）、表格行 22、菜单 24、正文 13px；命中区 ≥28×28。
3. **诚实三编码**：能力/结果状态用 **颜色 + 形状(图标) + 文字** 三重编码，`unknown` 永不显示为绿。

不做：伪造 macOS 红绿灯（Chromium `--app` 有原生标题栏）、URL 路由、多窗口、消费级大圆角卡片流。

---

## 2. Token 真源

| 层 | 文件 | 说明 |
|---|---|---|
| CSS 变量 | `apps/workbench-ui/src/styles/tokens.css` | **唯一真源**；light/dark 双套 + 首帧回退；`[data-quality="low"]` 与 `[data-interacting]` 降级；材质/阴影/hairline/动效 |
| TS 镜像 | `src/design/tokens.ts` | three.js 材质、画布、布局数学共用；与 CSS 变量逐值对应 |
| Tailwind 别名 | `tailwind.config.js` | 语义类（`bg-surface-1` / `text-ink-2` / `border-separator` / `rounded-panel` / `shadow-popover` …）；**保留默认调色板** |
| 基础层 | `src/styles/base.css` | 字体栈、`:focus-visible` 焦点环、滚动条、`prefers-reduced-motion`、低质量降级规则 |

### 2.1 关键取值（节选）

| 类别 | 值 |
|---|---|
| 强调色 | light `#0088FF` / dark `#0091FF` |
| 表面 | canvas / surface-1 / surface-2 / surface-3（语义层，禁止 hex 直写） |
| 文字 | ink-1 主 / ink-2 次 / ink-3 三 / ink-4 四；最低对比度 4.5:1 |
| 字号 | caption2 10 / caption 11 / footnote 12 / num 12(tabular) / body 13 / body-em 13/500 / subhead 15 / title3 17 / title2 20 / title1 26 |
| 字体栈 | `-apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI Variable Text", "Segoe UI", system-ui, "Microsoft YaHei", sans-serif`（离线，无 @font-face） |
| 间距 | 4 基数：2/4/6/8/12/16/20/24/32/40/48 |
| 圆角 | control 6 / menu 10 / panel 12 / window 26；嵌套同心 `r_inner = r_outer − gap` |
| 控件高 | 22 / 24 / 32；图标 16/20/24，`strokeWidth 1.5` + `absoluteStrokeWidth` |
| 材质 | mat-thin / mat-regular（72% + `blur(24px) saturate(180%)`）/ mat-thick / mat-popover；**可见模糊面 ≤3、半径 ≤24px、视口拖拽期 `[data-interacting]` 关模糊** |
| 阴影 | shadow-popover 三档合成；hairline `rgba(0,0,0,.10)` / `rgba(255,255,255,.12)`，**不参与布局** |
| 动效 | 100 / 150 / 200 ms，`cubic-bezier(0.32,0.72,0,1)`；退出更快；尊重 reduced-motion |

---

## 3. 组件库（`src/components/primitives/`，29 个导出）

| 组 | 组件 |
|---|---|
| 基础 | `Icon`（统一 lucide 封装）、`Kbd`、`cn` |
| 动作 | `Button`（primary/secondary/ghost/destructive × sm/md/icon）、`IconButton`（`aria-label` 类型强制）、`ToggleButton` |
| 布局 | `Panel`（唯一标题行：标题+图标+动作）、`SplitPane`/`ResizablePanel`/`ResizeHandle`、`Menu`/`MenuItem`、`Tabs`/`TabPanel` |
| 表单 | `Field`、`NumberInput`（单位后缀/步进/拖拽 scrub/一次提交）、`SliderField`、`Select`、`Checkbox`、`SegmentedControl` |
| 浮层 | `Tooltip`、`Popover`、`Dialog`/Sheet、`ConfirmDialog` |
| 状态 | `Badge`、`StatusPill`（六态三重编码）、`Toast`+`useToast`、`Skeleton`、`EmptyState`、`ErrorState`、`Spinner` |
| 数据 | `Table`、`VirtualList` |

约定：
- 唯一导入面 `import { Button, Panel } from "../components/primitives";`（barrel）；禁止深引用单文件。
- 所有交互控件受控、键盘可达、`focus-visible` 可见、四态（hover/active/disabled/focus）齐备。
- 图标一律走 `Icon`（禁用字符符号当图标）。

### 3.1 能力状态六态（`design/contracts.ts`）

| 状态 | 含义 | 呈现 |
|---|---|---|
| `live` | 真实可用 | 绿 + 圆形勾 |
| `degraded` | 可用但有降级（必须带原因） | 橙 + 三角 |
| `refused` | 显式拒绝（必须带原因 + 未修改承诺） | 红 + 方叉 |
| `library-only` | 有实现但产品不可达（库级） | 青 + 书库图标 |
| `absent` | 未实现 | 灰描边 + 禁止 |
| `unknown` | 未结算/未接线 | 灰蓝 + 虚线圈，**永不显示为绿** |

---

## 4. 无障碍与降级

- 图标按钮 100% `aria-label`；菜单 `role=menubar/menu/menuitem`；状态栏/徽标语义化；tab 序列合理。
- 正文对比度 ≥4.5:1；状态色不作为唯一通道（见六态三编码）。
- `prefers-reduced-motion`：动效降为直接切换；`prefers-reduced-transparency`：材质转不透明。
- `[data-quality="low"]`：全部 `backdrop-filter: none` + 实色回退；视口交互期同样关闭模糊（保证 3D 帧预算）。

---

## 5. 门禁

- `python tools/ui_gate/check_ui_tokens.py --strict`
  1) 扫描源码里使用的 token 类在真实 Tailwind 产物中必须命中；
  2) 校验字号阶梯；
  3) 拦截 `bg-fill/40` 这类静默失效的 alpha 修饰（应使用 `bg-selection-tint` / `bg-fill-zebra`）。
- `apps/workbench-ui/src/styles/token-contract.test.ts`：token/utility 契约单测。
- 视觉验收：`?theme=light|dark&sample=plate` 深链 + headless Chrome 六张截图
  （`docs/evidence/gui_waves/W8/screenshots/`）。
