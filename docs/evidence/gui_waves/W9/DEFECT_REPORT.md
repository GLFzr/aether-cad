# W9 · 顶栏按键「被挡住」缺陷报告（Lead）

日期：2026-12-09 · 分支：master · 修复前 HEAD：`69805d8`
状态：**根因已定位、已修复、已用真实指针验证**；分区交互审查（A1–A4）进行中。

---

## 1. 用户报告

> 「实际点击每一个顶栏按键都会被挡住，为了诸如此类的问题，派子代理真实全面交互并逐个截图审查」

现象特征：顶栏（AppBar / MenuBar / CommandBar）的按钮**点了没反应**——按钮本身有 hover/按下态，
但承诺的菜单/弹窗不出现，看起来像被什么盖住了。

## 2. 取证方法（可复现）

新增真实浏览器交互驱动 `tools/ui_audit/cdp.mjs`（Node 24 全局 `fetch`/`WebSocket`，零 npm 依赖）：

- `scan`：枚举区域内交互控件，对每个控件用 `document.elementFromPoint` 在自身像素上做 5 点
  命中采样，输出 `hitContainsSelf` / `occluderChain`（遮挡者的 z-index、pointer-events、rect）；
- `click`：用 **CDP 真实鼠标输入**（`mouseMoved → mousePressed → mouseReleased`，不是 `el.click()`）
  逐个控件点击，记录事件派发路径、DOM 前后 diff、**打开的面板自己是否在最上层**
  （`overlayDiag[].hitsSelf`）以及前/后/效果/面板截图；
- `seq`：JSON 脚本化的复合交互（打开菜单→截图→点条目→验证），每步可带 `expect`；
- `--real-pointer`：用 Windows `SendInput`（`SetCursorPos` + `mouse_event`）注入**操作系统级**点击，
  并用 `:hover` 链反查坐标映射是否正确——这是「用户本人点得到底有没有反应」的最终判据。

## 3. 根因：`z-popover` 被关在顶栏的层叠上下文里

`Popover` / `Menu` / `Select` 的面板渲染为触发器的 `absolute` 子节点（`z-index: var(--z-popover)` = 40）。
**z-index 只在最近的层叠上下文内部生效**，而顶栏三行都是
`position: relative; z-index: 10`（`z-chrome`）的层叠上下文：

- `appbar`、`menubar`、`commandbar` 是同级兄弟，**DOM 顺序靠后的兄弟压过靠前的**；
- 左/右/底停靠区（`left-dock`/`right-dock`/`bottom-dock`）同样是 `z-chrome`，且都在顶栏之后。

于是顶栏弹出的面板（z 40，但被困在 z 10 的上下文内）被这些「同级但更靠后」的上下文整体盖住。
机器证据（修复前，1440×900，Chromium，`menu_probe/`、`menu_probe2/`）：

| 控件 | 面板 DOM rect | `opacity/visibility` | 面板中心 `elementFromPoint` 命中 | 结论 |
| --- | --- | --- | --- | --- |
| 菜单栏「文件」 | (2,47,176,124) | 1 / visible | `div[data-testid="empty-state"]` ∈ `right-dock`（z 10） | 被右停靠区盖住 |
| AppBar「更多」 | (1260,27,176,288) | 1 / visible | `div[data-testid="empty-state"]` ∈ `right-dock` | 被右停靠区盖住 |
| AppBar「信息」 | (1142,27,268,108) | 1 / visible | `div` ∈ `commandbar`（z 10，后出现） | 被命令栏盖住 |
| 菜单栏「文件」上半段 | y 52–96 | 1 / visible | `div` ∈ `commandbar` | 被命令栏盖住 |

修复前的完整 32 控件点击记录（`click_topbars_1440/`）显示：
**所有点击 `delivered=true`（事件确实派发到了按钮），但 `09--menubar-file__effect.png`
里菜单完全不可见**——「DOM 里存在」≠「用户看得见」，这正是本缺陷的本质。

## 4. 修复：统一浮层宿主 `overlayLayer`

新增 `apps/workbench-ui/src/components/primitives/overlayLayer.tsx`：

- `#aether-overlay-root`：`<body>` 下唯一浮层宿主，`position: fixed; inset: 0;`
  `z-index: var(--z-popover)`，`pointer-events: none`（宿主自身不吃输入）；
- `OverlayPortal`：`createPortal` 到该宿主；
- `useAnchoredPanel`：由触发器**实时 rect** 计算 `position: fixed` 的 left/top，
  支持 `bottom-start/end`、`top-*` 翻转、视口 8px 夹取、视口高度上限、
  滚动/缩放/尺寸变化跟随（`useLayoutEffect` 先量后画，不闪跳）。

改造的三处浮层（全部带回归测试）：

| 文件 | 变化 |
| --- | --- |
| `components/primitives/Popover.tsx` | 面板 → `OverlayPortal` + `useAnchoredPanel`；外部点击判定补上 `panelRef`（面板已不在 `rootRef` 内） |
| `components/primitives/Menu.tsx` | 同上；`align="end"` → `bottom-end` 锚定 |
| `components/primitives/Select.tsx` | 同上；`matchTriggerWidth` 保持「与触发器等宽」语义，面板最高 256px |
| `components/primitives/overlayLayer.tsx` | 新增（宿主 + 锚定 hook，含缺陷说明） |
| `components/primitives/overlayLayer.test.tsx` | 新增 3 条回归：面板必须 portal 到宿主、不在顶栏 DOM 内、`position: fixed`、`pointer-events: auto`、宿主自身 click-through、菜单项可点且关闭 |

## 5. 修复验证（机器判据）

### 5.1 Headless 真实点击（`verify_fix/`，1440×900）

| 控件 | 修复前 `hitsSelf` | 修复后 `hitsSelf` | 修复后面板 rect / position |
| --- | --- | --- | --- |
| AppBar「信息」 | false | **true** | (1142,29,268,108) `fixed` z 40 |
| AppBar「更多」 | false | **true** | (1256,29,176,288) `fixed` z 40 |
| 菜单栏「文件」 | false | **true** | (8,49,176,124) `fixed` z 40 |

面板中心命中的元素链回到面板内部（`dd[data-testid=appbar-info-mode]` / 菜单项 `span/button`），
截图 `verify_fix/shots/03--menubar-file__overlay.png` 可见「新建/打开/保存/另存为/设置」下拉菜单。

### 5.2 真实窗口 + 真实指针（用户环境：Windows 175% 缩放，Chrome `--app` 最大化）

`docs/evidence/gui_waves/W9/realwindow/`：

- 窗口：Chrome `--app=http://127.0.0.1:7878/?theme=light&sample=plate`，
  物理窗口 3224×2076 @ (‑12,‑12)，屏幕 3200×2136，`devicePixelRatio=1.75`；
- **OS 级点击 5/5 送达**：⌘K、信息、更多、文件、帮助 —— `delivered=5/5`，
  `:hover` 链精确落在对应控件（如 `html/body/div/app-shell/appbar/div/command-palette-button`）；
- 5 个面板全部 `hitsSelf=true`、`position: fixed`；
- 真实截图 `os_after_click_file_top.png`：OS 点击「文件」后，下拉菜单**真实可见**，
  压在命令栏与左停靠区之上；
- `os_more_menu_open.png`：AppBar「更多」菜单真实可见（主题/密度/面板/语言/关于 11 项）；
- **端到端**：OS 点击「深色」→ `document.documentElement[data-theme]` 由 `light` 变 `dark`，
  菜单自动关闭（`probe_theme.js`：`{theme:"dark", menus:0}`），截图 `os_after_click_dark.png`。

## 6. 构建与门禁

`tools/ui_gate/pipeline.sh`（修复后一次跑通，`/tmp/pipe_w9.log`）：

- `tsc --noEmit`：0 错误
- `vitest run`：**543/543 通过**（65 文件；含新增 `overlayLayer.test.tsx` 3 条）
- `vite build` + `prebuilt.integrity.sha256` 重新生成并校验通过（bundle `index-C3juEmQr.js`）
- `cargo build -p aether-app --release`（OCCT NURBS bridge 已构建）+ `wp_i5_offline_ui` **8/8 通过**

## 7. 分区交互审查（A1–A4，进行中）

按 `AUDIT_PROTOCOL.md` 派 4 个子代理，用同一驱动逐控件真实点击 + 截图审查：

| 代理 | 范围 | 产出 |
| --- | --- | --- |
| A1 | AppBar 全部控件 + 其面板（⌘K/info/more 逐项） | `W9/A1_appbar/` |
| A2 | MenuBar 7 菜单 × 全部菜单项 | `W9/A2_menubar/` |
| A3 | CommandBar（4 stage + 14 命令 + 折叠；5 档视口宽度可达性） | `W9/A3_commandbar/` |
| A4 | 停靠面板/视口 HUD/时间线/状态栏/对话框/命令面板 + 同类层叠残留体检 | `W9/A4_panels/` |

审查结论与遗留缺陷汇总在 `W9/INTERACTION_AUDIT_SUMMARY.md`（子代理完成后由 Lead 合并）。

## 8. 子代理审查反馈 → 第二轮修复（R1–R5）

四个分区代理用同一驱动逐控件真实点击，共覆盖 AppBar 9 + MenuBar 7×54 + CommandBar 19 +
面板/视口/状态栏/对话框若干。所有 `covered` 类缺陷只剩 0 个（本轮根因已消除），但审查暴露出
**修复引入的 1 个回归 + 4 个独立缺陷**，均已修复并加回归测试：

| 编号 | 来源 | 现象（机器证据） | 根因 | 修复 |
| --- | --- | --- | --- | --- |
| R1 | A1-P2-1 / A2-D1 | 打开菜单/浮层后焦点仍停在触发钮，Esc 关不掉、↑/↓ 进不了菜单：`seq` 记录 `active.inPanel=false`、Esc 后 `menus=1` | 我的 portal 首帧用 `visibility:hidden` 定位，导致同一帧内的 `panelRef.focus()` / `focusItem()` 静默失败且不重试 | `overlayLayer.tsx` 首帧样式改为 `opacity:0`（可聚焦）+ 显式 `opacity:1`；`overlayLayer.test.tsx` 新增「首帧可聚焦」断言 |
| R2 | A3-D1 | 打孔/抽壳/圆角/倒角/镜像/曲面 6 个命令必失败：插入 `let drill_hole_1 = plate |> drill_hole(...)`，内核 `422 Unsupported AetherScript pipeline operation 'plate'` | `planOperatorInsert` / `planRawStatement` 误以为 `let b = a \|> op(...)` 是合法 DSL（`dsl.test.ts` 曾把错误形态写成期望）。内核实测：该形态 422，追加步形态 200（`probe_kernel_dsl.py`） | 新增 `findLastPipeline()` + `appendPipelineStep()`：feature 算子把 `\|> op(...)` 追加到**最后一条管线**末尾；primitive 仍新建 `let`。测试改为追加语义并断言不再生成 `let x = y \|>` |
| R3 | A3-D2 | 模型求值失败（HTTP 422）后 AppBar/状态栏误报「连接失败」，实际 `/api/health` 仍 200 | `syncWithBackend` 的 catch 一律 `backendStatus:"error"` | 用 `normalizeAetherError` 分类：`jsonrpc`/`refused`/`degraded`/HTTP 4xx = 内核已应答 → 保持 `live` 并记 `lastError`；仅 transport/timeout/5xx 才是连接错误 |
| R4 | A2-D2 | 菜单「检查 > 参数」看着可用、点了**完全没反应**（无 toast/dialog，右侧内页不变） | 宿主 `openParameterPanel()` 只展开右 dock、设 dock 面板为 inspector，而 inspector 自身的「属性/参数」是局部 state，命令无法切换 | 新增 `features/inspector/store/tabStore.ts` 频道；`InspectorPanel` 订阅并切页；宿主调用 `requestTab("params")`；新增组件级回归测试 |
| R5 | A1-P2-2 | ⌘K 面板里点「布尔…（并/减/交）」后**面板直接关闭、零反馈** | 该目录项 `execute` 只是 `openPalette("bool")`，而 `CommandPalette.run()` 在 executed 后无条件 `close()` | `run()` 在 dispatch 后检查 overlay 状态：若命令重新发布了「打开的面板」，则保留面板并把查询切到新 query（布尔父项 → 收窄为并/减/交三项）；新增 ⌘K 集成测试 |

**记录为非缺陷（诚实存档）**：
- A1-P3-C「Windows 上显示 ⌘K 但实际是 Ctrl+K」——项目冻结决策 D-050 规定窗口文案采用 macOS
  符号语言；`shortcuts/keys.ts` 的绑定与 `formatChord` 已按平台区分，属于设计取舍，不改。
- A3-D3「切换 stage 只改状态属性与高亮」——阶段目前只是工作台上下文位，未见产品承诺更多。
- A2-D3 原生文件选择器 headless 不渲染——环境限制，已证明 `<input type=file>` 被真实触发。

### 8.2 第二轮补充修复（A4 反馈：三处 P1 遮挡/可达性）

A4 在面板/视口/层叠体检中发现 **同类遮挡问题仍有 3 处**（都不是顶栏，但正是用户说的
「诸如此类的问题」），均已修复并实机验证：

| 编号 | 来源 | 现象（机器证据） | 根因 | 修复 |
| --- | --- | --- | --- | --- |
| F1 | A4-P1-1 | 视口左下工具条 17 个按钮全部点不到：中心命中 `line-editor-input`，点「测量」后工具不激活 | 命令行 `absolute bottom-1 left-1 z-20` 正好压在 HUD 工具条 `bottom-2 z-10` 上 | 命令行高度通过 CSS 变量 `--viewport-line-editor-offset: 30px` 上移 HUD 工具条；`ViewportHUD` 用 `bottom-[var(--viewport-line-editor-offset,0.5rem)]`，独立使用保持原布局 |
| F2 | A4 跟进 | 修 F1 后仍有 17 个按钮命中错位：点「选择工具」(305,745) 实际激活「适配视图」(378,745)；`elementFromPoint` 在 x 288–400 全部返回同一按钮 | `.hit-area::after { position:absolute; inset:-4px }` 在按钮 `position:static` 时以最近的定位祖先（工具条面板）为包含块，**一个按钮的隐形扩热区盖住整条工具条**（最后绘制的那个按钮吃掉全部点击） | `.hit-area { position: relative }`（布局无副作用，扩热区回到控件自身） |
| F3 | A4-P1-2 | 视口右键菜单未 portal：在 (600,400) 打开时底部 ~25px 被 `overflow-hidden` 裁掉；在 (330,640) 打开时仅 ~148/413px 可见、其余不可达且被命令行覆盖 | 菜单是 `viewport3d{overflow:hidden}` 内的 `absolute z-20` 容器 | 改为 `OverlayPortal` + `position:fixed`，按视口 8px 夹取（实测 (330,640) 打开后 rect=(330,479,176,413)，`inViewport=true / hitsSelf=true / inOverlayRoot=true`，15 个菜单项可点） |

同轮 P3 修正：
- 状态胶囊高度：`h-4` 在本项目 2px 间距标度下=8px，小于 16px 状态图标 —— compact 改 `h-6`(16px)、常规 `h-7`(20px)；
- 停靠区「过滤/刷新」禁用但无原因：补 `title` 原因文案，并让 `IconButton/Button/MenuItem/CommandBar`
  的 disabled 保留指针事件（`cursor-not-allowed` + 抑制 hover 变色），使诚实原因可被鼠标看到；
- 960px 自动折叠阈值由严格 `<` 改为 `<=`（960 宽时视口曾被压到 <480px）；
- `nurbs_patch`/`nurbs_surface` 默认控制网由不可行的 2×2 改为可行的 3×3（degree-2 需 ≥3 个控制点）。

## 9. 最终验证（修复后构建 `index-CEBK9Qyi.js`）

| 项 | 机器判据 | 结果 |
| --- | --- | --- |
| 顶栏真实点击 | `click_topbars` 32 个可选控件 `delivered` | **32/32**，blocked 0，无「无可见效果」 |
| 菜单/浮层可见可点 | `overlayDiag[].hitsSelf`（info/more/文件/帮助） | **全部 true**，`position=fixed, z=40, inOverlayRoot` |
| 键盘可达 | 打开菜单后 `activeElement` 在菜单内；↓ 移动；Esc 关闭并归还焦点 | 全部通过（`verify_final/focus`） |
| 6 个建模命令 | 各在干净示例上真实点击 → `status-steps` 增加、`backend=live`、无错误横幅 | hole/fillet/shell/chamfer/mirror **5/6 步**、surface **5/7 步**，全部无错误 |
| 422 不再误报连接失败 | 提交不可能圆角 → 横幅显示内核 422 原因，胶囊仍 `LIVE`，正文不含「连接失败」 | 通过 |
| 检查>参数 | 点击后右 dock `参数` tab `aria-selected=true` | 通过 |
| ⌘K「布尔」父项 | 面板保持打开、查询变 `bool`、出现并/减/交三项 | 通过 |
| HUD 工具条 | 14 个视口按钮 `hitSelf` 全 true；点「测量」→ `aria-pressed=true` | 通过 |
| 右键菜单 | 边缘处打开 `inViewport=true`、全项可点 | 通过 |
| 960px 布局 | `data-docks-auto-collapsed=true`，视口区宽 904px | 通过 |
| 测试/构建 | `tsc` 0；`vitest` **551/551**（66 文件）；manifest 一致；`wp_i5_offline_ui` **8/8**；Lead 门禁 `tools/lead_gate/gates.sh W9` → **ALL_GATES=1**（FMT/CLIPPY×2/DOCS/TEST×3 全 0，2026-12-09 @ `5709ade`） | 通过 |
| 真实窗口 + OS 指针（175% 缩放、最大化） | 5 个顶栏控件 `delivered=5/5`、`:hover` 链正确、面板 `hitsSelf` 全 true；OS 点「深色」→ `data-theme=dark` | 通过（`realwindow_final/`） |

## 10. 证据索引

| 路径 | 内容 |
| --- | --- |
| `W9/AUDIT_PROTOCOL.md` | 审查口径 / 状态词表 / 工具用法 |
| `W9/menu_probe/`、`W9/menu_probe2/` | 修复前遮挡取证（`overlayDiag`/`topmostChain`） |
| `W9/click_topbars_1440/` | 修复前 32 控件真实点击基线（含「菜单不可见」截图） |
| `W9/verify_fix/` | 修复后 headless 复验（`hitsSelf=true` + 面板可见截图） |
| `W9/realwindow/` | 真实窗口 + OS 指针验证（菜单可见、主题切换端到端） |
| `W9/scan_*`、`W9/seq_*` | 视口宽度/菜单项枚举等中间证据 |
| `tools/ui_audit/{cdp.mjs,os_click.ps1,plans/}` | 审查工具与脚本计划 |
