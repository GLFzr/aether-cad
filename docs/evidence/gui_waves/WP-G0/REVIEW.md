# WP-G0 · 设计系统基础层 — 独立审查报告（REVIEW）

| 项 | 值 |
|---|---|
| 审查对象 | commit `5a948c9`（`feat(gui/G0): design-system foundation …`，基线 `7a9e579`） |
| 审查者 | `rev-g0`（未参与实现；无记忆独立复核：只以本机实测 + 本提交代码为准，REPORT 与作者日志只作线索） |
| 日期 | 2026-12-08 |
| 实测环境 | Windows 11 + MSYS bash；node v24.21.0；pnpm 11.28.5；vitest 2.1.9；vite 6.4.6；`apps/workbench-ui/tsconfig.json` `strict: true` |
| 复核时 HEAD | 复核开始时 HEAD=`5a948c9`；复核期间并行 WP 追加了 `cb37530`（仅新增 `tools/ui_gate/*`，**G0 路径零改动**，已用 `git diff 5a948c9..HEAD -- <G0 写域>` 验证为空）。工作树另有其他 WP 的未跟踪文件（`src/features/**`、`src/{layout,commands,shortcuts,api,store}/**` 等）与未提交的 `App.tsx`/`App.test.tsx` 改动，均**不属于本提交**，不计入结论。 |
| 交付物 | 本文件（唯一写入） |

---

## ① 判定

**有条件可信（Conditionally Trustworthy）**。

设计系统主体的质量高于该阶段一般水平：token 真源完整、light/dark 双主题与 `color-scheme` 正确、Tailwind 保留默认调色板（旧 `App.tsx` 未破）、28 个 primitive 模块（34 个导出组件）受控且键盘可达、i18n 镜像有类型保障、全局 Provider 真实挂在 `main.tsx`、零外链/零新依赖/dist 未动等硬纪律全部实测通过；`tsc --noEmit` 0 错、`vitest` 125/125 全绿（58 旧 + 67 新）均独立复现。

但存在 **6 个 P1 缺陷**，其中 2 个属于「token→工具类别名」这一层（2 个 token 未落地却被 7 处代码使用；`fill/selection` 的 alpha 修饰符被静默丢弃导致 Table 选中/斑马行样式完全不存在），2 个属于控件行为（Dialog/Popover 焦点管理随父组件重渲染失稳；NumberInput `onCommit` 重复/空提交），1 个属于契约与计划口径冲突（能力状态词表缺 `library-only`/`absent`，G6 无法诚实表达）。全部可在 **G0 自有写域**内以小补丁关闭，不需要重新设计，因此不判"打回"；但在 **C1–C6 关闭前不应把 G0 标为 FREEZE，也不应让 G5/G6 按现接口接线**。

### 判定条件（关闭后才算"可信"）

| # | 条件 | 对应问题 | 关闭节点 |
|---|---|---|---|
| C1 | 补齐 `text-num` / `text-body-em` 两个 token 与 Tailwind 别名（或替换 7 处使用） | P1-1 | W1 内（先于 G1 开工） |
| C2 | 修复 `fill`/`selection` 的 alpha 别名（改三元组或新增 tint token），并加"源码使用的类必须出现在构建 CSS"的断言 | P1-2 | W1 内（先于 G4/G5 表格） |
| C3 | Dialog/Popover 焦点 effect 改为依赖 `[open]`（回调用 ref 持有）+ 回归测试 | P1-3 | W1 内（先于 G5 sheet/面板） |
| C4 | NumberInput `onCommit` 只在值真正变化时触发 + 回归测试 | P1-4 | W1 内（先于 G5 参数/历史） |
| C5 | Lead 裁定能力状态词表：扩展 `StatusKind` 或冻结 `library-only/absent` 的映射，并同步计划/REPORT | P1-5 | 最迟 W3 前（G6 开工前） |
| C6 | 低质量档真正关闭 `backdrop-filter`（并处理 `[data-interacting]` 期对比度） | P1-6 | W2/W3 前（G3/G7 性能验收前） |
| C7 | 修正 REPORT 中 4 处数字/口径、把 `AppProviders.tsx` 补进写域记录、清理 `ThemeName`/`Locale` 私拷 | P2-1/P2-2/P3 | 随 G0 补丁一起 |

---

## ② 实测命令与输出摘要（全部本机重跑，未采用作者日志）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
# → 无输出，exit 0（复核时间 23:06，HEAD=5a948c9）

node "$PNPM" --dir apps/workbench-ui exec vitest run
# → Test Files 16 passed (16) / Tests 125 passed (125) / Duration 2.91s，exit 0
#   新增 14 个文件 67 条与 REPORT §6 完全一致；旧 src/App.test.tsx(2) + src/workbench.test.ts(56) 未被本提交改动且全绿

node "$PNPM" --dir apps/workbench-ui exec vite build --outDir <仓库外临时目录> --emptyOutDir
# → 1608 modules transformed；CSS 41.01 kB / JS 760.35 kB；built in 2.80s，exit 0
#   产物 index.html：含 "AETHER-CAD Industrial Workbench" 与 id="root"；0 个 http(s) URL；CSS 中 0 个 @font-face
#   注：本次构建扫描到了工作树里其他 WP 的未跟踪源文件（Tailwind content 为 ./src/**），
#   CSS 体积 41,011 B 略大于 REPORT 记录的 40,091 B；JS 体积 760,350 B 与 REPORT 760,354 B 一致，
#   说明入口依赖图一致，差异可归因于并行未跟踪文件被 content 扫描，不能据此判 REPORT 失真。
```

### 纪律核查（本机 grep，非作者日志）

| 检查 | 命令 | 结果 |
|---|---|---|
| 外链 | `grep -rn "http[s]*://" src/{styles,design,components/primitives,i18n}`（排除 127.0.0.1） | **0 命中** |
| 字体/CDN | `grep -rn "font-face\|fonts.googleapis\|cdn\." src index.html` | **0 命中** |
| 硬编码 hex | `grep -rnE "#[0-9a-fA-F]{3,8}" src/components/primitives src/design` | 仅 `design/tokens.ts`（46 处，允许的真源镜像）；primitives 内 **0** |
| 依赖 | `git diff 7a9e579..HEAD -- apps/workbench-ui/package.json apps/workbench-ui/pnpm-lock.yaml` | **空**（Tailwind 仍 3.4，零新依赖） |
| 构建产物 | `git status --porcelain apps/workbench-ui/dist apps/workbench-ui/prebuilt.integrity.sha256` | **空**（dist/清单未动） |
| C5 字样 | `grep -n 'AETHER-CAD Industrial Workbench\|id="root"' apps/workbench-ui/index.html` | 仍在；`index.html` 0 外链；`crates/aether-app/tests/wp_i5_offline_ui.rs:307,311,330` 三断言均满足 |
| 既有测试 | `git show --name-only 5a948c9 \| grep test` | 仅新增 14 个 `primitives/*.test.tsx`；`App.test.tsx`/`workbench.test.ts` 未改 |
| 类型/族规范 | `grep -rn ": any\|as any\|@ts-ignore\|console.log" <G0 路径>` | 0 `any`、0 `@ts-ignore`、0 调试输出；唯一 eslint-disable 在 `Menu.tsx:125`（有意） |
| 外部 import | 统计 G0 新代码 import 来源 | 仅 `react` / `react-dom` / `lucide-react`（+ vitest/testing-library 测试） |

### token 与报告数字复核

| 项 | 实测 | REPORT 声称 | 结论 |
|---|---|---|---|
| `tokens.css` 唯一 token | **131**（`grep -oE -- '--[a-z0-9-]+:' \| sort -u`） | 131 | ✅ |
| token 声明处 | **221**（root 131 + dark 39 + 首帧镜像 39 + low 8 + dark-low 4） | 182 | 数字可解释（=root+dark+low 178+4），但描述"含首帧回退镜像"与 182 不符 → P3 |
| 131 token 是否进入产物 CSS | **131/131 全部存在** | 全部存在 | ✅（本机构建复验） |
| dark 块 vs 首帧镜像一致性 | 39 条 = 39 条（逐名可对齐） | 手工镜像 | ✅ |
| zh-CN / en 词条 | **191 / 191**（类型 `Record<MessageKey,string>` 强制镜像） | 191 / 191 | ✅ |
| glossary | **16** 条 | 16 | ✅ |
| 新增源文件 / 行数 | 46 个 / **6,830 行**（6417 + tailwind.config 277 + index.css 11 + main 13 + index.html 12 = 6830） | 46 / 6,830 | ✅（口径含配置/HTML，可接受） |
| 测试行数 | 1,265 行 | 1,265 | ✅ |
| 控件数 | **28 个 primitive UI 文件 / 34 个导出的 React 组件**（含 MenuItem/TabPanel/SkeletonText 等子组件） | "29 个通用控件" | 与 REPORT §1.5 自身"28 个 UI"矛盾 → P3 |
| tsc / vitest / build | 0 错 / 125 绿 / 成功 | 同 | ✅ |
| CSS 产物 | 本机 41,011 B（被并行未跟踪文件污染）；JS 760,350 B ≈ 760,354 B | 40,091 / 760,354 B | JS 一致；CSS 差异有可解释原因，不判失真 |

---

## ③ 七维度逐条结论与证据

### 维度 1 · token 真源：**通过（附条件 P1-1/P2-4/P2-5）**

**已验证（为什么可以放心）**

- `styles/tokens.css` 是单真源：131 个唯一变量覆盖 02 报告 §3 要求的全部颜色角色 —— 画布/`surface-1..3`（`tokens.css:33-36`）、`accent`/`accent-fg`（39-40）、`ink1..4`（43-46）、`fill/(hover/press)`（49-51）、`separator`/`border-strong`（52-53）、`selection`/`selection-inactive`/`focus-ring`（54-56）、**11 色系统状态**（59-69，red/orange/yellow/green/mint/teal/cyan/indigo/purple/pink/brown）、材质 6 件套（71-86）、blur 四档 + 三条预算（89-97）、阴影三档（100-105）。
- 字号/间距/圆角/控件/图标/动效/层级齐全：8 档字号（`114-138`，含 line-height/tracking）、4px 网格间距（141-153）、圆角 11 档 + concentric gap（156-166）、控件 20/22/24/32 + 行高 22/24/28 + 栏高（169-180）、图标 16/20/24 + `stroke 1.5`（183-186）、动效 0/100/150/200 + 4 条 Apple 曲线（189-197）、z 6 档（200-205）。
- 双主题与 `color-scheme` 正确：`:root{color-scheme:light}`（30）与 `:root[data-theme="dark"]{color-scheme:dark}`（210）；`@media (prefers-color-scheme:dark){:root:not([data-theme])}`（262-313）只做首帧回退，与 dark 块逐行镜像（39=39，实测可对齐）；`[data-quality="low"]` 降级档存在（318-334）。
- 材质数值与 02 §3.6 完全一致（`mat-thin` .62/18px/170%、`mat-regular` .72/24/180、`mat-thick` .86/32/160、`mat-popover` .96/8、`mat-scrim` .35）；`inspector 不透明` 要求由 `.mat-chrome`（`tailwind.css:22-26`）+ `bg-surface-1` 满足。
- TS 镜像与 CSS 一一对应（抽查 5+3 组全部精确相等）：light `canvas #ECECEE`↔`236 236 238`、dark `surface1 #242426`↔`36 36 38`、light `status.yellow #FFCC00`↔`255 204 0`、dark `accent #0091FF`↔`0 145 255`、`fontSize.body 13/16/−0.08`↔`--text-body-*`；另核 `radius.window 26`、`space[12] 64`、`duration.exit 100`、`blur.thick 32`、`control.lg 32`、`zIndex.toast 60` 均一致（`design/tokens.ts:85-306` vs `tokens.css`）。
- Tailwind 只做 `extend`、保留默认调色板：独立构建中仍生成 `.bg-slate-950`、`.text-slate-100`、`.bg-emerald-500\/20`、`.text-white`；旧 `App.tsx` 的 slate/emerald 类不失效（`tailwind.config.js:8-10,26-73`；`index.html` 移除旧 body 硬编码类是为了让浅色主题生效，见 P2-9）。
- 编译产物 131/131 token 全部存在；`.mat-*`、`.hairline-*`、`.hit-area`、`focus-visible`、`prefers-reduced-motion`、`[data-interacting]` 均在产物 CSS 中命中。

**问题**

- **P1-1**：02 §3.2.2 明确定义 `text-num`（12/16 + tabular-nums，02:180）与 `text-body-em`（13/16/500，02:175），且 02 §3.8 推荐配置里就有这两个 key（02:385,390）；本提交的 `tailwind.config.js:103-168` 与 `tokens.css:114-138` **都没有它们**，但代码已在使用：`NumberInput.tsx:281`、`SliderField.tsx:100`、`Table.tsx:89,182`、`EmptyState.tsx:43`、`ErrorState.tsx:66`、`Toast.tsx:200`（共 7 处）。构建 CSS 中 `text-num` / `text-body-em` 均 **0 命中**（见 ②），即这些类静默无效：数字列/输入框未获得 12px 数值字阶，Toast/空态/错误标题未获得 500 字重。下游 G5/G6 会照抄这些类，缺陷会扩散。
- **P1-2**：`bg-selection/20`（`Table.tsx:173`）与 `even:bg-fill/40`（`Table.tsx:174`）在产物 CSS 中 **0 命中**。原因：`fill`/`selection` 两组在 `tailwind.config.js:38-58` 映射为完整色值（`var(--fill-primary)`、`var(--selection-bg)`），Tailwind 无法对其套 alpha 修饰符，直接丢弃该工具类；而 02 §4.9 的表格规范（02:611）恰好写了 `even:bg-fill/40`，02 §3.8 自身配置（02:355,359）也用了完整色值 —— 这是**规范自带的自相矛盾**，实现照抄后表现为：Table 的选中行高亮、斑马行在真实构建里完全不可见（只剩 `data-selected` 属性）。G4/G5 的表格选择反馈会失效。
- P2-4：`fontFamily` 别名没有指向变量，而是把系统字体栈**字面量复制**（`tailwind.config.js:75-101` vs `tokens.css:108-112`），加上 `design/tokens.ts:207-210` 共三份；改字体栈要三处同步。`backdropSaturate`（config:214-218）是无人使用的死配置。建议 `ui: "var(--font-ui)"`（Tailwind 支持）删掉重复。
- P2-5：02 §8.2 明确"只用 8 档（10/11/12/13/15/17/22/26）"（02:986），本实现的 8 档为 10/11/12/13/15/17/**20**/26（`tokens.css:114-138`），且 token 名与 02 §3.2.2 的语义名整体错位（02 的 `title3`=15/20、`title2`=17/22、`title1`=22/26；本实现对应 17/22、20/25、26/32），`callout`/`num-mono`/`largeTitle` 未落地。REPORT §2.3 披露了 8 个数值，但没有给"02 名 → G0 名"的映射表，下游若对照 02 用 `text-title3` 期望 15px 会得到 17px。属规范偏差/文档缺口，不是运行错误。
- P3：浅色 `--shadow-inner-highlight` 为全透明（`tokens.css:105`），02 §3.5 的顶部高光在浅色实际不存在；图标只实现 16/20/24（02 §3.7 还要求紧凑行 12/14，02:331），`NumberInput`/`StatusPill` 已出现 1.75 描边与 16px 混用。
- 对比度：本提交未做自动测量（REPORT §8.3 已承认，留 G-8）。注意 `ink-3`（35% α）用于单位后缀/占位是 02 允许的"非关键"用法（02:131-141），但 `text-status-red` 的 11px 错误文案在浅色 `surface-1` 上按 HIG 原值只有 ~3.5:1，低于 02 §3.1.3 对"状态色作文字"的 4.5:1 要求，且 02 给出的 high-contrast 变体（02:88-105 第 4/5 列）未 token 化；G7 的 axe-lite 必须覆盖。

### 维度 2 · 控件库质量：**有条件通过（P1-3/P1-4/P2-3/P2-7/P2-8）**

抽检 8 个（按任务书指定）：NumberInput、Menu、Tooltip、StatusPill、SplitPane、Toast、Table、VirtualList；另浏览 Button/IconButton/ToggleButton/SegmentedControl/Tabs/Select/Dialog/Popover/Checkbox/SliderField/Field/Icon/Kbd/Spinner/Skeleton/EmptyState/ErrorState/ConfirmDialog/Badge。

**共性（做得好，可放心）**：全部受控（`value/onChange` 或 `open/onOpenChange`、`size/onResize`、`checked/onCheckedChange`）；`IconButton.label` 编译期必填（`IconButton.tsx:24-33`）；焦点环统一来自 base 层 `:focus-visible`（`base.css:124-131`）；颜色全部语义 token（0 hex）；禁用态统一 `disabled:opacity-40`；图标全部经 `Icon`（lucide + `absoluteStrokeWidth`，`Icon.tsx:42-60`）；`aria-*` 角色覆盖面广（menu/menuitemradio/tablist/dialog/combobox/listbox/radiogroup/spinbutton/list/table）。

| 控件 | 受控/键盘/aria 结论 | 具体证据与问题 |
|---|---|---|
| NumberInput | ✅ 受控、`role=spinbutton`+aria-value*、↑↓/Shift×10/Alt×0.1、Enter 提交、Esc 还原、clamp、`aria-valuetext` 含单位、inputMode=decimal | `NumberInput.tsx:247-285`。**P1-4**：`onCommit` 语义不纯（见下）；P3：有 `error` 时 hint 节点不渲染但仍留在 `aria-describedby`（`321-330`），悬空引用；步进按钮 `tabIndex=-1` 但方向键可替代（`297,308`），可接受。 |
| Menu | ✅ `role=menu/menuitem(radio)`、↑↓/Home/End/Enter/Esc/Tab、Esc 回焦触发按钮、勾选在右侧、`Kbd` 不用字符 | `Menu.tsx:128-160,185-219,240-265`。**P2-7**：禁用项用原生 `disabled`（`248`）→ 键盘/AT 无法聚焦，`disabledReason`（title，`247`）只能鼠标悬停看到，违背计划 §5.1#5"禁用原因必须可见/可读"的诚实要求；建议只用 `aria-disabled` 保持可聚焦。无首字母 type-ahead（对 4 个下游 WP 是体验缺口，非阻塞）。 |
| Tooltip | ✅ 400ms 延迟、`aria-describedby` 始终指向节点、`aria-keyshortcuts`、Esc/按下即隐、disabled 不显示 | `Tooltip.tsx:81-120,122-140`。P3：Esc 未 `stopPropagation`（Dialog 内按 Esc 会同时关 Dialog）；hidden 节点仍被 describedby 引用（常见取舍）。 |
| StatusPill | ✅ 四态 `data-status`、**色/形/文三重编码**（`40-52`）、`text` 必填、`role=status`+aria-label | `StatusPill.tsx:59-84`；测试断言 unknown 非绿（测试侧）。P2-6：契约注释说 degraded 必须带 fallback、refused 必须带原因（`contracts.ts:51-60`），但 `detail` 可选、类型不强制；P3：每颗 pill 都是 `role=status` 活区，表格里多颗会有播报噪音。 |
| SplitPane | ✅ `role=separator`+aria-orientation/valuenow/min/max、键盘 ±10（Shift 5）/Home/End/双击复位、尺寸完全外部受控 | `SplitPane.tsx:98-118,120-158,163-249`。P3：`onChangeEnd?.(value)`（`95,117`）用的是 prop 值，指针拖拽极快时可能落后一帧（通常父层同步刷新可掩盖）；鼠标拖拽未自动化（REPORT §8.2 已承认）。 |
| Toast | ✅ Provider+`useToast`、默认 4s 自动消失、hover/focus 暂停、action、error=`role=alert`、手动关闭 | `Toast.tsx:89-129,139-163,170-224`。**P2-3**：外层 `role=region aria-live=polite`（`150-156`）与条目 `role=status/alert`（`181-183`）嵌套，可能双重播报；P3：暂停恢复后重新计满时长、队列超 `maxVisible` 时无提示。 |
| Table | ✅ `<table>`+`caption sr-only`+`th scope=col`+`aria-sort`（按钮）、数字右对齐+tabular-nums、键盘 Enter/Space 选行、空态、sticky 表头 | `Table.tsx:83-136,140-193`。**P1-2**：选中行/斑马行背景类不生效（见维度 1）；**P2-8**：行 `tabIndex=0`（`160`）但没有 `aria-selected`/grid 语义，100 行就是 100 个 Tab 停靠点，AT 无法知道哪行选中。 |
| VirtualList | ✅ 固定行高窗口化（O(1)）、`role=list/listitem`+`aria-setsize/posinset`、显式 `height`（jsdom 可测，REPORT 已说明）、空态 | `VirtualList.tsx:49-94`。P3：行本身不可聚焦（由 renderRow 决定，可接受）；`items` 缩短时 `scrollTop` 未 clamp（`53-55`）会短暂空白；`onRangeChange` 若调用方内联设置 state 可能触发循环（`57-59`）。 |

**深色可读性**：组件全部走语义 token（`bg-surface-*`/`text-ink-*`/`status-*`），dark 值由 token 覆盖，未见硬编码颜色；`text-white` 仅用于 destructive 按钮白字（`Button.tsx:44`，可直接换 `text-accent-fg`，P3 token 纪律）。**结论：可用，但需先修 P1-3/P1-4，并在接入期补 P2-7/P2-8。**

**P1-3（Dialog/Popover 焦点失稳，最影响下游）**：`Dialog.tsx:92-132` 的 effect 依赖 `[open, onClose]`，`Popover.tsx:67-76` 依赖 `[open, onOpenChange]`。React 中父组件每次重渲染都会重建内联回调（用例中的 `onClose={() => setOpen(false)}`，`TableDialog.test.tsx:111` 即此写法），导致 effect cleanup + setup 重跑：cleanup 先把焦点还原到触发器，setup 再把焦点抢到对话框/弹出层第一个可聚焦元素。表现：**在带输入框的 Dialog/Sheet 里打字（父层因受控 state 更新而重渲染）→ 每敲一键焦点被抢走**。G5 的"参数编辑 sheet（边看边改）"正好命中该场景。修复：回调放 `useRef`、依赖只留 `[open]`，并补"打开后父组件 setState，焦点仍在输入框"的测试。
**P1-4**：`NumberInput.tsx:135-151` 的 `commit()` 无条件 `onChange+onCommit`；Enter 提交（`170-174`）后再 blur（`275-278`）会**第二次提交同一个值**，Esc 还原（`175-179`）后 blur 也会提交一次，方向键在边界处（`153-159` clamp 后值不变）仍触发 `onCommit`。REPORT/JSDoc 承诺 `onCommit` 是"one transaction"（`NumberInput.tsx:7-9`），G5 用它写历史 → 会产生重复/空事务。修复：记录 lastCommitted，值未变（或 Esc 未修改）时不触发。

### 维度 3 · 契约冻结：**有条件通过（P1-5/P2-6）**

- `design/contracts.ts`（255 行）只 `import type {ReactNode}`，无运行期 React 依赖（`18`），符合"纯类型/frozen 常量"要求。
- **无重复定义**：`grep -rn "interface CommandDescriptor"` 全仓 **1 处**（`contracts.ts:176`）；`PanelSlot/StatusKind/NumberFormatSpec/Locale/ThemeMode/ToastKind/PanelSlotId` 也各 1 处。
- `PanelSlot`（`123-138`）字段足够承载 G1：稳定 `id`、`titleKey`、lucide 名字 `icon`、`slot`、`order`、`default/min/maxSizePx`、`collapsible/defaultCollapsed`、`persistKey`、`render?()`；尺寸/折叠持久化明确归壳层，primitive 不写 storage（注释 117-121）。缺 `floatable/visible` 等不在本轮范围，可接受。
- `CommandDescriptor`（`176-194`）覆盖菜单条/命令区/⌘K/右键/快捷键五通道的共同字段：`id/titleKey/category/keywords/defaultKeys/icon/enabled/disabledReasonKey/dangerous/hidden/execute`。**关于任务书提示的"缺 pending"**：`pending` 属运行时状态而非命令静态描述，放 G2 注册表/store 正确，不算缺字段；但（a）`enabled=false` 时 `disabledReasonKey` 仅为注释约束（`186-188`），类型不强制；（b）数据驱动的动态禁用原因（如 refused 原因来自后端）无法由静态字段表达，G2 必须在渲染层派生 —— 这两点需在 G2 开工说明中写死，否则诚实性红线 C12 会漏。另：`Menu` 实际消费的是自己的 `MenuItemDescriptor`（`Menu.tsx:31-47`），**不是** `CommandDescriptor`，REPORT §10.5"Menu 消费 CommandDescriptor"不准确（G2 需要做映射层，P3 文档）。
- `NumberFormatSpec`（`213-239`）覆盖 unit/precision/min/max/step/factor/trim/space/showSign + `DEFAULT_NUMBER_FORMAT_SPEC`，能满足 G5/G6 基本数值展示；缺"千分位分组"与"null 值策略"（`formatNumber` 用"—"兜底，`format.ts:85`），建议 G5 前补 `grouping?`（P3）。
- **P1-5（契约与计划冲突）**：`StatusKind` 冻结为 Gate-S 四态 `live/degraded/refused/unknown`（`contracts.ts:61-77`），与 03 §6.2 四态对齐（03:509-522），本身自洽；但计划 §2 C12 的硬性词表是 `live/degraded/refused/library-only/absent`（`GUI_OVERHAUL_PLAN.md:70`），05 §0.1 同样使用 `library-only/absent`（05:19-20），G6 的"能力清单（tools/list 实时）+ 诚实性徽标"必须表达这两个状态。用 `refused` 代替 `library-only`、用 `unknown` 代替 `absent` 都违反 C12（refused=显式拒绝，library-only=产品不可达；absent=确定不存在，unknown=未结算）。需 Lead 在 W3 前扩展 `StatusKind`（并同步 REPORT/03）或冻结映射表；这是唯一跨 WP 的契约裁决项。
- P2-1：两处"私拷"违反"契约单一定义"精神——`design/tokens.ts:19` 自定义 `ThemeName = "light"|"dark"`（等价于 `ResolvedTheme`，未 import）；`i18n/glossary.ts:163` 用内联 `"zh-CN"|"en"` 而非 `Locale`。结构兼容所以 tsc 不报错，但契约扩展时会漏改；建议改为 import 类型。
- P2-6：`StatusKind` 的"degraded 必须带 fallback、refused 必须带原因"只写在 JSDoc，`StatusPill.detail?` 可选（`StatusPill.tsx:28-34`）；建议把 `StatusPillProps` 做成 discriminated union（degraded/refused 必填 detail），把诚实性要求变成编译期约束。

### 维度 4 · i18n：**通过（P3 备注）**

- zh/en **191/191 全量镜像**；`en` 声明为 `MessageDictionary = Record<MessageKey,string>`（`en.ts:8-10`、`zh-CN.ts:233-236`），漏译 = tsc 错误（类型机制成立；本机统计 191=191 对齐）。
- 缺 key 行为：当前语言 → en 回退 → key 本身；DEV `console.warn`，**任何情况不抛错**（`i18n/index.ts:69-86`），有 6 条测试覆盖（含临时删键触发回退）。
- `<html lang>` 同步：`applyDocumentLang`（`99-102`）由 `initI18n`（`136-144`）与 `setLocale`（`108-121`）调用；`AppProviders` 首渲染 + 挂载后各调一次（`AppProviders.tsx:85,90`）；测试验证 zh→en 时 `document.documentElement.lang` 变化。
- localStorage 记忆：`aether.locale`（`25`，读写 try/catch 降级）；`index.html` 出厂 `lang="zh-CN"` 与默认语言一致。
- 抽查 10 条中英一致性（全部通过）：`common.ok` 确定/OK（zh:17/en:12）、`menu.open` 打开…/Open…（68/63）、`view.hiddenLine` 隐藏线/Hidden Line（99/94）、`model.shell` 抽壳/Shell（109/104）、`status.unknown` 未结算/Unsettled（151/146）、`error.max` 不能大于 {max}/Must be at most {max}（181/177）、`unit.mm2` mm²/mm²（167/162）、`panel.resetSize` 恢复默认宽度/Reset panel width（221/217）、`a11y.stepperHint`（208/204）、`table.emptyDescription`（229/225）；占位符 `{term}/{min}/{max}` 两侧一致。
- P3：`useT()` 返回 `(key: string)`，调用点不是编译期 key 检查，拼错 key 只会静默显示 key 本身（REPORT 已说明策略，可接受但应在 G0 文档强调）；`zh-CN.ts:6` 注释分组写"time"而实际键在 misc；`glossary.ts:163` locale 类型私拷（P2-1）。

### 维度 5 · 主题/全局壳：**有条件通过（P1-3/P1-6/P2-3/P2-11）**

- `main.tsx:7-13` 真实包上 `<AppProviders><App/></AppProviders>`（StrictMode 保留，`App.tsx` 未改）；`AppProviders.tsx:84-99` 顺序 = ErrorBoundary → ThemeProvider → ToastProvider → 业务，`initI18n()` 在首渲染与挂载后调用。
- ThemeProvider（`theme.tsx:105-175`）：light/dark/system 三态、`data-theme` + `data-theme-mode` + `class="dark"` + localStorage、system 下监听 `matchMedia` 变化、首帧用 state initializer 同步应用（避免闪白）；`color-scheme` 由 token 块提供。测试 3 条覆盖写入/恢复/toggle/无 Provider 抛错。
- ErrorBoundary（`AppProviders.tsx:40-72`）：`getDerivedStateFromError` + ErrorState + 重试 + 自定义 fallback + onError；fallback 不依赖任何可能失败的 Provider（ErrorState 只用无 Provider 的 `useT`），`#root` 有 100% 高度（`base.css:10-14`），**渲染期错误不会白屏**；但事件处理器/异步错误不捕获（React 标准边界，非缺陷），错误页也没有"重新加载"按钮（`error.boundary.reload` 词条未用，P3）。
- base.css：`prefers-reduced-motion`（`133-151`）+ 手动 `[data-reduced-motion]`（`153-161`）+ `[data-interacting="true"]` 关 blur（`166-172`）+ 统一 focus-visible（`124-131`）+ 细滚动条（10px 命中，可见 thumb 4px；`94-121`）均存在。
- **P1-6**：`[data-quality="low"]` 只把 `--blur-*` 置 0（`tokens.css:318-334`），而 `.mat-thin/regular/thick/popover` 的 `backdrop-filter: blur(var(--blur-*)) saturate(...)` 仍在（`tailwind.css:29-57`）——`blur(0px)` 不等于 `none`，合成层/背景采样仍在；02 §5.3 的降级策略明确要求 low 档 `backdrop-filter:none` + 高不透明度实色（02:813-830）。另 `[data-interacting]`（`base.css:166-172`）只去 filter、不抬不透明度，mat 62%/72% 半透明无模糊地压在 3D 视口上，文字对比度有风险（02 §5.1 要求文字底衬不依赖 blur）。修法：加两条 `:root[data-quality="low"] .mat-*{backdrop-filter:none}` 与 interacting 期的实色背景，并在 G3 接 `data-quality`/`data-interacting` 时验收。
- P2-11（渲染期副作用）：`initI18n()` 在 `AppProviders` 渲染体内调用（`85`）、`applyResolvedTheme()` 在 `useState` 初始化器内调用（`theme.tsx:110-114`）——渲染期副作用；当前幂等且 StrictMode 双跑无害，但违反 React 纯度，建议移到模块初始化/useLayoutEffect。
- P2-3：Toast 嵌套活区（见维度 2 的 Toast 行）；P2-11：Dialog 只做了 Tab 循环，未给背景 `inert`/`aria-hidden`（`Dialog.tsx:140-204`），模态期间 AT 仍可浏览背景（可留到 G7 a11y 收口）。

### 维度 6 · 纪律：**通过（2 处程序性偏差，P2-2/P2-9）**

- 零外链、零 `@font-face`/Google Fonts/CDN、零硬编码 hex（tokens.ts 除外，且 tokens.ts 是明确允许的 TS 镜像真源）、零新依赖（package.json + pnpm-lock.yaml 零 diff）、Tailwind 仍 3.4、dist 与 `prebuilt.integrity.sha256` 零改动、`index.html` 保留 C5 三要素且无外链、既有 58 条测试与 `App.tsx` 未改、图标只用 lucide、无 `any`/`@ts-ignore`/调试输出。以上均为本机 grep/构建实证，非引用作者日志。
- **P2-2（写域）**：计划 §5 G0 写域白名单（`GUI_OVERHAUL_PLAN.md:124`）不含 `src/components/AppProviders.tsx`，本提交新增了该文件；REPORT §1 的写域自述（`REPORT.md:9`）也漏列它。该文件不属于其他 WP 写域、无冲突，且维度 5 的全局壳要求确实需要它；建议 Lead 在写域台账中补记（或把文件移到 `src/design/`），并在 REPORT 补正。
- P2-9：`index.html` 除 `lang` 外还删除了旧 `<html class="dark">` 与 `<body class="bg-slate-950 …">`（`git show 5a948c9 -- index.html`）。计划 G0 行写的是"仅 title/lang"（plan:124），但保留旧类会让浅色主题永远被覆盖，属**合理越界**；建议在 REPORT/审查台账中显式记录该偏离，避免后续 WP 误判写域。旧壳在 G1 重写前会因 Tailwind `spacing` 覆盖（`p-4`=8px 而非 16px，`tailwind.config.js:170-184`）出现密度临时变化 —— 功能不破、测试全绿，但 G1 必须按新 token 重排（见 ⑤ G1 风险）。
- 未误改他人写域：对比 `git show --stat`，除上述新文件外全部落在 G0 白名单内（`styles/design/i18n/primitives/main/index.css/tailwind/index.html/docs`）。

### 维度 7 · 报告准确性：**有条件通过（数字基本准确，4 处口径偏差）**

已核实为真的关键数字：131 token ✅；125 测试 ✅；67 新增 ✅；58 旧测试保留 ✅；14 个新测试文件 ✅；1,265 测试行 ✅；46 个源文件 ✅；6,830 非测试行 ✅（口径含 tailwind.config/index.html）；16 个测试文件 ✅；tsc/vitest/build 全绿 ✅；构建产物 0 外链/0 `@font-face`/C5 保留 ✅。**未发现"夸大测试数量/谎报绿灯"类问题。**

偏差（均不影响功能）：

1. **P3**："29 个通用控件"（REPORT:18）与同报告 §1.5 的"28 个 UI + 3 个基础设施"（REPORT:63）矛盾；实测 28 个 UI 模块 / 34 个导出组件。建议统一为"28 个 primitive 模块（34 个导出组件）"。
2. **P3**："182 处声明（双主题 + 首帧回退镜像）"（REPORT:222）与实测 221 不符；182 = root131 + dark39 + low8 + dark-low4（不含 39 条首帧镜像）。建议写明"221 处声明（含首帧镜像 39 条）"。
3. **P3**："本 WP 未 commit"（REPORT:8）在交付物中已成历史陈述——`5a948c9` 已包含本 REPORT（提交作者/时间与报告描述不一致，仅文档口径问题）。
4. **P3**：§10.5 称"`Menu`/后续 ⌘K 都消费 `CommandDescriptor`"（REPORT:443）不准确——`Menu` 消费 `MenuItemDescriptor`（`Menu.tsx:31-47`），G2 需要映射层。
5. 说明（非偏差）：REPORT 记录 CSS 40,091 B，本机独立构建 41,011 B；JS 760,354 vs 760,350 B 一致，判定为并行未跟踪源文件被 Tailwind content 扫描所致，不据此判 REPORT 失真。

---

## ④ 问题分级

### P0（阻断，0 项）

无。没有导致全量不可用、数据层破坏或纪律硬违规（外链/新依赖/dist 漂移）的问题。

### P1（交付 G1–G6 前必须修，6 项）

| # | 文件:行 | 问题 | 影响 | 建议修法 |
|---|---|---|---|---|
| P1-1 | `tailwind.config.js:103-168`；`tokens.css:114-138`；使用点 `NumberInput.tsx:281`、`SliderField.tsx:100`、`Table.tsx:89,182`、`EmptyState.tsx:43`、`ErrorState.tsx:66`、`Toast.tsx:200` | 02 §3.2.2/§3.8 要求的 `text-num`(12/16) 与 `text-body-em`(13/16/500) 未定义，7 处使用静默无效 | 数值列/输入框字阶与强调正文不正确；G5/G6 抄用同类会扩散 | 在 tokens.css 加 `--text-num-*`/`--text-body-em-*`，config 加两个 fontSize key；或把这 7 处改为现有 `text-body/font-medium` + `tabular-nums`；补 1 条"产物 CSS 必须含所用类"的脚本断言（可并到 C2） |
| P1-2 | `tailwind.config.js:38-58`；`tokens.css:49-56`；`Table.tsx:173-174` | `bg-selection/20`、`even:bg-fill/40` 因 alpha 修饰符无法作用于完整色值变量而**不生成 CSS**（本机构建 0 命中） | Table 选中行/斑马行不可见（只剩 `data-selected`），G4/G5 表格选择反馈失效 | 把 `fill`/`selection` 改为空格分量三元组 + `rgb(var(--x) / <alpha-value>)`（需同步 tokens.css 值；TS palette 保持独立色值不受影响），或新增 `--selection-tint`/`--fill-zebra` 实色 token；加"源码 class 必须在产物 CSS 命中"的断言防回归 |
| P1-3 | `Dialog.tsx:92-132`（依赖在 132）；`Popover.tsx:67-76`（依赖在 76） | 焦点管理 effect 依赖不稳定回调；父组件每次重渲染即重跑，焦点被抢到弹层第一个可聚焦元素 | Dialog/Sheet 内受控输入每敲一键丢焦点；Popover 面板内交互被打断；G5 参数 sheet 直接命中 | 回调放 `useRef`（onCloseRef/onOpenChangeRef），依赖改 `[open]`；补"打开后父层 setState 焦点仍在输入框"的回归测试 |
| P1-4 | `NumberInput.tsx:135-159,170-179,275-278` | Enter 提交后 blur 再次提交；Esc 还原后 blur 提交旧值；边界处 ↑↓ 也提交（值未变） | G5 历史层出现重复事务/空事务；`onCommit` 文档承诺的"one transaction"不成立 | 记录 lastCommitted（或 dirty 标记），值未变化（含 Esc 还原）时跳过 `onChange/onCommit`；补提交次数断言（Enter→blur 只 1 次、Esc→blur 0 次、边界 ↑ 0 次） |
| P1-5 | `contracts.ts:61-77`；`GUI_OVERHAUL_PLAN.md:70,113`；`05_kernel_capability_matrix.md:19-20`；`03_industrial_cad_ux_patterns.md:509-522` | 计划 C12 的能力词表含 `library-only`/`absent`，契约 `StatusKind` 只有 Gate-S 四态；G6 能力清单无法诚实标注 | G6 若用 refused/unknown 冒充会违反 C12 诚实性红线（G-7） | Lead 在 W3 前裁决：扩展 `StatusKind` 为 6 态并同步 `STATUS_LABEL_KEYS`/i18n（推荐），或冻结 `library-only→degraded?` 等映射并在计划/REPORT 记录；不要留到 G6 自行决定 |
| P1-6 | `tokens.css:318-334`；`tailwind.css:29-57`；`base.css:166-172` | `[data-quality="low"]` 仅把 blur 半径置 0，`backdrop-filter` 仍生效（blur(0) 非 none）；`[data-interacting]` 只去 filter 不抬不透明度 | 02 §5.3"最重要一节"的降级承诺未落地：弱 GPU 上性能不降；交互期半透明无模糊底上的文字对比度走低 | 增加 `:root[data-quality="low"] .mat-thin,.mat-regular,.mat-thick,.mat-popover{backdrop-filter:none;-webkit-backdrop-filter:none}`；interacting 期给 mat 面补实色/不透明度；G3 接开关、G7 按帧时间验收 |

### P2（应修/应记录，不阻断并行开工，11 项）

| # | 文件:行 | 问题 | 影响/建议 |
|---|---|---|---|
| P2-1 | `design/tokens.ts:19`；`i18n/glossary.ts:163` | `ThemeName` 私拷 `ResolvedTheme`；glossary locale 内联字面量私拷 `Locale` | 契约扩展时漏改风险；改为 `import type { ResolvedTheme, Locale }` |
| P2-2 | `apps/workbench-ui/src/components/AppProviders.tsx`（新增）；`REPORT.md:9`；plan:124 | 新文件不在计划 G0 写域白名单，REPORT 写域自述亦漏列 | 无冲突，但破坏写域纪律可审计性；Lead 补台账/REPORT（或移到 `src/design/`） |
| P2-3 | `Toast.tsx:150-163,180-193` | 外层 polite 活区 + 条目 role=status/alert 嵌套 | 可能双重播报；建议只保留条目活区或外层改普通容器 |
| P2-4 | `tailwind.config.js:75-101,214-218` | fontFamily 字面量复制字体栈（未指向 `--font-ui`），`backdropSaturate` 死配置 | 三处字体栈漂移风险；`ui: "var(--font-ui)"`、删无用配置 |
| P2-5 | `tokens.css:114-138`；`02:175-181,986` | 字号名与 02 语义名整体错位（title3 17 vs 15 等），`callout/num-mono/largeTitle` 未落地 | 下游按 02 取名会拿错字号；在 REPORT/GUI_DESIGN_SYSTEM 给"02 名↔G0 名"映射表 |
| P2-6 | `contracts.ts:51-60`；`StatusPill.tsx:28-34`；`contracts.ts:186-188` | degraded/refused 的必带语义、disabled 必带原因均只写在注释，类型不强制 | 诚实性红线可被静默绕过；建议 discriminated union |
| P2-7 | `Menu.tsx:240-251` | 禁用项用原生 `disabled` → 不可聚焦，disabledReason 键盘/AT 不可达 | 违反"禁用原因必须可见可读"；改 `aria-disabled` + 保留可聚焦，补测试 |
| P2-8 | `Table.tsx:156-176` | 行可聚焦但无 `aria-selected`/grid 语义，所有行进 Tab 序 | AT 无法感知选中；建议 roving tabindex + `aria-selected`（或行内选择按钮） |
| P2-9 | `index.html`（diff）；`tailwind.config.js:170-184` | index.html 越出"仅 title/lang"删除了旧 html/body 类（合理但需记录）；spacing 覆盖使旧壳 `p-4`=8px | 记录偏离；G1 必须按 token 重排旧壳，避免 G1 前后视觉密度跳变被误判回归 |
| P2-10 | `tokens.css:59-69`；`02:88-105,131-141` | 状态色作文字未做 high-contrast 变体/对比度检查；11px 错误文案 `text-status-red` 在浅色面约 3.5:1 | G-8 axe-lite 前补 high-contrast token 或至少测量记录；`ink-3` 仅限非关键 |
| P2-11 | `Dialog.tsx:140-204`；`AppProviders.tsx:85`；`theme.tsx:110-114` | Dialog 背景未 inert/aria-hidden；`initI18n()`/`applyResolvedTheme()` 渲染期副作用 | 前者留 G7 a11y；后者移到模块初始化/useLayoutEffect（当前幂等，不阻塞） |

### P3（低优先/文档，≥7 项）

`--shadow-inner-highlight` 浅色为透明（`tokens.css:105`）；图标 12/14 未实现（`02:331`）；Menu/Select 缺 type-ahead；Tooltip Esc 不 stopPropagation；NumberInput 有 error 时 hint id 悬空；Toast 暂停重计时；VirtualList items 缩短不 clamp scrollTop；`Button.tsx:44` `text-white` 未用 `accent-fg`；i18n 调用点 key 无编译检查；`error.boundary.reload` 词条未用；zh-CN 注释分组 "time"；REPORT 4 处口径（见维度 7）。
此外 `--space-12:64px` 与 02 §3.3 正文"只允许 0–11"不同，但与 02 §3.8 推荐配置一致（02:396），不判问题。

---

## ⑤ 对下游 G1–G6 的风险提示

| WP | 可放心使用 | 必须注意 |
|---|---|---|
| **G1 外壳** | `ThemeProvider/useTheme`（mode/resolved/setMode/toggle）、`PanelSlot` 契约、`AppProviders` 已在 main 挂载、`Panel/SplitPane/ResizablePanel/Menu/Tabs` 均受控可接 | ① spacing 数字是 token 编号不是 Tailwind 默认（`p-4`=8px、`gap-2`=4px），外壳必须按 token 语义写；② `Menu` 是呈现层，`MenuItemDescriptor`≠`CommandDescriptor`，需映射；③ 写域新增 `AppProviders.tsx` 需 Lead 记账 |
| **G2 命令/快捷键** | `CommandDescriptor` 字段可承载五通道；`Kbd/Menu` 可复用 | ① 动态禁用原因/执行中状态要在 G2 注册表派生（静态字段不够）；② `enabled=false` 必须补 `disabledReasonKey`（建议 G2 自加运行时断言）；③ 命令执行应自行去重（避免双击） |
| **G3 视口** | `palette/viewportColors/hexToThreeColor` 提供数值色（`tokens.ts:377-406`）；`data-interacting`/`data-quality` 规则已在 base/token | ① `[data-quality="low"]` 目前不会真正去掉 `backdrop-filter`（P1-6）；② interacting 期半透明 mat 的对比度需自测；③ 视口颜色/网格色取自 token 而非新造 hex |
| **G4 树/编辑器/时间线** | `VirtualList`（固定行高 + aria-setsize）、`Tabs`、`Panel`、`SplitPane` 可组合 | ① `VirtualList` 要求固定行高与显式 `height`，变高行需自研；② Tree 行选中语义（`aria-selected`/roving）需自建，勿照抄 `Table` 的行 tabIndex；③ 编辑器的 `text-num-mono` 需求本库未提供（02:181），需 G4 自行补 token 或先提扩展 |
| **G5 检查器/参数** | `NumberInput`（spinbutton+单位+clamp+键盘）、`SliderField`（aria-valuetext）、`Select`、`Field`、`StatusPill` 可直接用 | ① Dialog/Sheet 有 P1-3 焦点 bug，参数 sheet 前必须修；② `onCommit` 有 P1-4 重复提交，历史层要做幂等或等修复；③ 数值列需 `text-num`（P1-1）；④ 表格选中不可见（P1-2） |
| **G6 交付/诊断/能力** | `Toast/ErrorState/EmptyState/Skeleton/Spinner`、`Dialog/ConfirmDialog`、i18n 全链路可用 | ① 能力状态词表缺口 P1-5 必须先裁定，否则 `library-only/absent` 无法诚实显示；② 导出面板/回执表格注意 Table 选择/斑马缺陷；③ 错误中心用 ErrorState + Toast 时注意 Toast 嵌套活区播报 |
| **G7 集成/打包** | 构建链独立复现成功（vite 2.8s、单 chunk）；dist/清单当前未动 | ① 必须重建 `dist` → 重生成 `prebuilt.integrity.sha256` → `cargo test -p aether-app --test wp_i5_offline_ui`（8/8），否则 C5 测试跑的是旧产物；② 三尺寸×双主题截图前先修 P1-1/P1-2/P1-6，否则截图上会暴露字阶/选中/降级问题；③ 建议把"源码所用 Tailwind 类必须在产物 CSS 命中"加入 ui_gate 管线 |

---

## ⑥ 结论

**WP-G0 的设计系统地基是真实、可用的，但还不是可以直接冻结的"完成态"。**

我验证了什么、为什么可以放心：

1. **真源与主题**：131 个 CSS token 全部落地并进入产物 CSS；light/dark 与首帧镜像逐条对齐；`color-scheme` 双主题正确；TS 镜像与 CSS 抽查 5+3 组数值全部精确一致；Tailwind 仅 extend、默认调色板保留（旧壳类仍生成）。设计系统最核心的"单一真源 + 主题可切换"目标是达成的。
2. **纪律**：零外链、零远程字体、零硬编码 hex（tokens.ts 除外）、零新依赖、dist/清单零改动、C5 三要素与 Rust 断言兼容、既有 58 测试与 `App.tsx` 未动；`tsc --noEmit` 0 错、`vitest` 125/125（58+67）独立复现。没有发现 author 自述与实测的系统性偏差。
3. **契约与 i18n**：`CommandDescriptor/PanelSlot/StatusKind/NumberFormatSpec` 各只有一处定义，字段总体足够承载 G1–G6；i18n 191/191 类型强制镜像、回退不抛错、`<html lang>` 同步、localStorage 记忆，抽查 10 条中英一致。
4. **控件与全局壳**：抽检 8 个控件全部受控、键盘可达、aria 覆盖到位；Provider 栈真实挂在 `main.tsx`；ErrorBoundary 渲染期错误不白屏；`prefers-reduced-motion`/`data-interacting` 规则在 base.css。

为什么仍判"有条件可信"而非"可信"：我发现了 6 个 P1，其中 token 别名缺口（P1-1/P1-2）会让下游复制到错误的字阶/不可见的表格选择，Dialog/NumberInput 行为缺陷（P1-3/P1-4）会直接卡住 G5 的 sheet 与历史层，契约词表缺口（P1-5）会让 G6 违反诚实性红线，低质量档缺陷（P1-6）使 02 中最关键的降级承诺落空。它们**全部位于 G0 自有文件、合计预计 ≤200 行补丁**即可关闭，不需要推翻 token 架构或契约形状，因此不判"打回"；但在 C1–C6 关闭前，G0 不应被标 FREEZE，G5/G6 不应按现接口接线。

建议 Lead 的处置：让 G0 作者按 ④ 的 P1 清单出一个 `fix(gui/G0)` 补丁（含回归测试），Lead 复核后把本 REVIEW 的判定改为"可信"并解锁 W2/W3；P2 可按"修/记录"两类分别关闭；P3 与 REPORT 口径修正随补丁一起合入。

---

### 附：可复跑命令（本审查独立使用）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
node "$PNPM" --dir apps/workbench-ui exec vitest run
node "$PNPM" --dir apps/workbench-ui exec vite build --outDir /tmp/g0-check --emptyOutDir   # 注意：会扫描工作树里其他 WP 的未跟踪 src 文件

grep -rn "http[s]*://" apps/workbench-ui/src/{styles,design,components/primitives,i18n} | grep -v 127.0.0.1
grep -rn "font-face\|fonts.googleapis\|cdn\." apps/workbench-ui/src apps/workbench-ui/index.html
grep -rnE "#[0-9a-fA-F]{3,8}" apps/workbench-ui/src/components/primitives apps/workbench-ui/src/design
git diff 7a9e579..5a948c9 -- apps/workbench-ui/package.json apps/workbench-ui/pnpm-lock.yaml
git status --porcelain apps/workbench-ui/dist apps/workbench-ui/prebuilt.integrity.sha256

# 本审查新增的两个关键断言（复跑构建后执行）
CSS=/tmp/g0-check/assets/*.css
grep -c "bg-selection" $CSS            # 期望 >0，实际当前 0（P1-2）
grep -c "text-num" $CSS               # 期望 >0，实际当前 0（P1-1）
```
