# A1 · AppBar（顶栏第一行）真实交互审查

- 审查对象：`[data-testid="appbar"]` 内全部 9 个 DOM 控件 + 它们打开的面板（⌘K 命令面板 / 信息浮层 / 更多菜单 11 项）
- 构建：`index-C3juEmQr.js`（Lead 的 portal 修复后构建），服务 `http://127.0.0.1:7878`
- 环境：Windows，Chromium `--headless=new`，调试端口 **9461**，主视口 **1440×900**（另测 1024/1280/1920 宽）
- 工具：`tools/ui_audit/cdp.mjs`（`scan` / `click` / `seq` / `shot` / `eval`）。**所有点击均为 CDP `Input.dispatchMouseEvent`（mouseMoved→Pressed→Released）真实输入事件，未使用 `el.click()`**；复合流程用 seq JSON 计划（`op: click/wait/shot/overlay/eval/key/type/hover`）
- 时间：2026-12-09
- 截图判读：关键截图逐张 `read_image` 人工判读（本目录 147 张 PNG，判读约 25 张）

## 0. 结论摘要（先看这个）

| 项 | 数值 |
| --- | --- |
| AppBar DOM 控件总数（scan 枚举） | **9**（其中 1 个按契约隐藏：`document-unsaved-dot` 0×0） |
| `works` | **9**（其中 6 个为只读展示元素，契约=可读/未被遮挡；3 个为真交互控件） |
| `disabled-with-reason` | **0**（AppBar 无 disabled 控件；3 个触发键都有 `title`：命令面板/应用信息/更多） |
| `dead` | **0** |
| `covered` | **0** ← 修复确认：顶栏面板被盖住的缺陷**已消失** |
| `clipped` | **0**（1024/1280/1440/1920 四档均无越界、无裁剪） |
| `unknown` | **0**（未验证项在 §6 单列，不计入控件状态） |
| 真实点击送达率 | `click.json`：8/8 `delivered=true`，0 blocked；`scan.json`：0 个中心点被占（全部 5/5 点命中自身） |

**一句话**：portal 修复有效——AppBar 的信息浮层、更多菜单、⌘K 面板现在都在最上层、可点、内容完整，11 个菜单项全部真实生效。**但仍有 1 个 P2 键盘可达性缺陷：面板/菜单打开后焦点没有进入面板，导致 Esc 关不掉、方向键进不了菜单（详见 §5-P2-1）**，以及 3 个 P3 观察。

## 1. 逐控件表（机器判据）

数据源：`scan/scan.json`（1440×900）、`click/click.json`、`seq/*/sequence.json`。`hitSelf`=`elementFromPoint(控件中心)` 命中控件自身或其后代；`5/5`=`pointsContained/pointTotal`。

| # | 控件 | 真实点击送达 | 期望（契约） | 实际（机器判据） | 状态 | 证据 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `app-brand`（◆ AETHER-CAD，span） | ✔ delivered=true | 静态品牌标签，无点击语义 | hitSelf=true，5/5 点命中；点击后全文文本无变化、activeElement 仍 BODY（无隐藏行为） | `works`（展示型） | `scan/01--app-brand.png`、`seq/probe-click-app-brand/sequence.json` |
| 2 | `document-name`（未命名.aether，span） | ✔ delivered=true | 静态文档名；dirty 点由 G4 后置 | hitSelf=true 5/5；文本可读；点击无变化 | `works`（展示型） | `scan/02--document-name.png` |
| 3 | `document-unsaved-dot` | —（不可见，1/9） | 保留 API：`dirty=false` 时按契约 `hidden` | rect 0×0、`hidden`、`aria-hidden=true` → 不是用户可见控件 | `works`（隐藏契约） | `scan/scan.json`（`counts.invisible=1`） |
| 4 | `appbar-backend`（状态容器） | ✔ delivered=true | 承载后端状态胶囊 | hitSelf=true 5/5，中心命中内部 span | `works`（展示型） | `scan/03--appbar-backend.png` |
| 5 | `status-pill`（role=status） | ✔ delivered=true | 只读状态，三编码（色/形/字），不得编造 | 文本 `LIVE 127.0.0.1:7878`；`title="正常: LIVE 127.0.0.1:7878 — 延迟 —"` 可读；hitSelf 5/5。**但胶囊高度 8px < 图标 16px（P3-A）** | `works`（展示型）+P3-A | `scan/04--status-pill.png`、`seq/probe-status-pill-size.json` |
| 6 | `appbar-latency` | ✔ delivered=true | 诚实占位（不编造延迟数值） | 文本 `延迟 —`，`title="延迟 —"`；hitSelf 5/5 | `works`（展示型） | `scan/05--appbar-latency.png` |
| 7 | `command-palette-button`（⌘K） | ✔ delivered=true | 打开命令面板，可搜索/执行/关闭 | 面板 `dialog 640×548`（400,90），`hitSelf=true`，`inOverlayRoot` 独立 portal，86 条命令，焦点在 `command-palette-input`；Ctrl+K 同效；Esc 关闭；搜 `fillet`→`model.fillet(live)`→点击→诚实 toast「已插入 DSL 片段 / 已插入 fillet_1（fillet），正在求值…」并关闭 | `works` | `click/shots/06--command-palette-button__overlay.png`、`seq/palette/*`、`seq/probe-hotkey/sequence.json` |
| 8 | `appbar-info` | ✔ delivered=true | 打开信息浮层，内容完整、可点击关闭 | 浮层 `dialog 268×108`（1142,29），`position:fixed z-index:40`，`inOverlayRoot=true`、`insideAppbar=false`；**7/7 采样点命中面板自身**；内容：标题 + 「离线参数化 CAD 工作台」+ 模式 `live` + 内核端点 `127.0.0.1:7878` + 界面语言 `zh-CN` + 构建/能力说明；↓ 可开、点外部可关。**Esc 关不掉、焦点不进面板（P2-1）** | `works` +P2-1 | `seq/info/sequence.json`、`seq/info/shots/05--info-panel-crop.png`、`click/shots/07--appbar-info__overlay.png` |
| 9 | `appbar-more` | ✔ delivered=true | 打开「更多」菜单，11 项各自生效 | 菜单 `role=menu 176×288`（1256,29），`position:fixed z-index:40`，`inOverlayRoot=true`；**5/5 采样点 + 11/11 菜单项中心全部命中自身**；11 项全部 enabled 且逐项验证真实效果（§3）；点外部/再点触发器可关。**Esc 关不掉、焦点不进菜单（P2-1）** | `works` +P2-1 | `seq/more_open/sequence.json`、`seq/more_open/shots/06--more-menu-crop.png`、`click/shots/08--appbar-more__overlay.png` |

> **关于 `click.json` 里展示型控件的 `sigDelta.textChanged=true / textLenDelta=-2`**：这是全局正文哈希抖动（视口右下渲染统计、延迟占位随帧刷新），**不是点击结果**。对照实验：`seq/probe-drift`（不点击、仅等待 1200ms）正文长度 1622 不变；`seq/probe-click-app-brand`、`seq/probe-click-status-pill` 点击后全文差分 `changed=false`、activeElement 仍 `BODY` → 点击这些只读标签确实不产生任何功能变化（也非 dead：它们没有承诺动作，无 hover/focus 语义）。

## 2. ⌘K 命令面板流程（真实点击链）

| 步骤 | 真实操作 | 机器判据 | 结果 |
| --- | --- | --- | --- |
| 1 | 点击 `command-palette-button` | dialog 640×548，hitSelf=true，`optionCount=86`，active=`command-palette-input` | 打开 ✔ |
| 2 | `Input.insertText` 输入 `fillet` | `query="fillet"`，`optionCount=1`，`{id:"model.fillet", state:"live"}` | 搜索 ✔ |
| 3 | 点击第一条 `command-palette-option` | 面板关闭；toast=「已插入 DSL 片段 / 已插入 fillet_1（fillet），正在求值…」 | 真实执行 + 诚实反馈 ✔ |
| 4 | 按 Esc | `command-palette` 节点消失 | 关闭 ✔ |
| 5 | 重新打开，输入 `布尔` | `query="布尔"`，`optionCount=1`，`{id:"model.boolean", state:"live"}` | 搜索 ✔ |
| 6 | 点击第一条 | 面板关闭；**toast=0、无任何后续面板/状态变化** | ⚠ 见 §5-P2-2（跨区） |
| 7 | Ctrl+K / Meta+K | Ctrl+K → `paletteOpen=true` 且输入框获焦；Meta+K → 无反应 | Windows 平台实际 chord=Ctrl+K（P3-C） |

截图：`seq/palette/shots/04--palette-open-full.png`、`09--palette-query-fillet-crop.png`、`12--after-fillet-click-full.png`、`19--palette-query-boolean-full.png`、`22--after-boolean-click-full.png`。

## 3. 「更多」菜单 11 项逐项真实点击（每项独立 reload）

判据全部为点击后 DOM 状态 + 重开菜单看勾选位置；每项 `expect` 均为 true（`failed=0`）。

| 序 | 菜单项 | 点击后机器判据 | 重开菜单勾选 | 结果 | 证据 |
| --- | --- | --- | --- | --- | --- |
| 1 | 浅色 | `html[data-theme=light]`、`data-theme-mode=light`、`localStorage aether.theme=light`；深色下点回浅色亦验（roundtrips） | 浅色 ✔ | works | `seq/more-theme-light/*`、`seq/roundtrips/*` |
| 2 | 深色 | `data-theme=dark`、`theme-mode=dark`、stored=dark，AppBar 背景 `rgb(36,36,38)` | 深色 ✔ | works | `seq/more-theme-dark/shots/08`、`12--menu-reopen-theme-dark.png`、`shots/dark-url-theme.png` |
| 3 | 跟随系统 | `theme-mode=system`，`data-theme=light`（headless 默认系统浅色） | 跟随系统 ✔ | works（仅浅色系统态，见 §6） | `seq/more-theme-system/*` |
| 4 | 紧凑 | `appbar[data-density=compact]`、`html[data-density=compact]` | 紧凑 ✔ | works | `seq/more-density-compact/*`、roundtrips 常规→紧凑回切 |
| 5 | 常规 | `appbar[data-density=regular]` | 常规 ✔ | works | `seq/more-density-regular/shots/08` |
| 6 | 设计历史面板 | `left-dock[data-collapsed=true]`；再点恢复 false（roundtrips） | 勾消失→恢复 ✔ | works | `seq/more-panel-left/*`、`roundtrips/shots/18--left-collapsed-full.png` |
| 7 | 属性检查器面板 | `right-dock[data-collapsed=true]`→恢复 false | 勾消失→恢复 ✔ | works | `seq/more-panel-right/*`、`roundtrips/shots/25--right-collapsed-full.png` |
| 8 | 时间线面板 | `app-shell[data-timeline-collapsed=true]`→恢复 false | 勾消失→恢复 ✔ | works | `seq/more-panel-timeline/*`、`roundtrips/shots/32--timeline-collapsed-full.png` |
| 9 | 中文（简体） | 先切 English（`lang=en` 验证）再点回：`lang=zh-CN` | 中文 ✔ | works | `seq/more-language-zh/*`（19 步） |
| 10 | English | `html lang=en`，AppBar/菜单栏/命令栏变英文 | English ✔ | works（i18n 覆盖率见 P3-B） | `seq/more-language-en/shots/08--after-language-en-full.png` |
| 11 | 关于 AETHER-CAD | toast 出现：`关于 AETHER-CAD / 离线参数化 CAD 工作台` | —（非 check 项） | works | `seq/more-about/shots/08--after-about-full.png` |

补充：菜单互斥已验证（info 与 more 只保留一个，双向 `failed=0`）；点击外部关闭、再点触发器 toggle 关闭（`aria-expanded=false`）均生效 —— 见 `seq/more_open`、`seq/probe-hotkey`。

## 4. 修复确认（对照修复前基线）

| 判据 | 修复前（Lead 记录，`menu_probe*/`） | 修复后（本次实测） |
| --- | --- | --- |
| 信息浮层中心命中的元素 | `commandbar` 内 div（被命令栏盖住） | `dd[data-testid="appbar-info-mode"]`（面板自身内部）；7/7 采样点 self |
| 更多菜单中心命中的元素 | `right-dock` 内 `empty-state`（被右侧停靠盖住） | 菜单项内 `span`；5/5 采样点 self、11/11 项 self |
| 面板定位/层级 | `absolute`，困在 appbar 层叠上下文（z-chrome=10）内 | `position:fixed`、`z-index:40`、`closest('#aether-overlay-root')=true`、`closest('[data-testid=appbar]')=null` |
| scan 遮挡计数 | — | 1440：`fullyCovered=0`、`partiallyCovered=0`、0 个中心点被占 |
| 真实点击 | delivered 全 true 但"看不见" | 8/8 delivered，且面板截图可见、可点、可继续操作 |
| 多宽度 | — | 1024/1280/1920：9 控件全部 hitSelf，无越界；1024/1280 下 info 浮层 `(726,29,268,108)/(982,29,268,108)`、更多菜单 `(840,29,176,288)/(1096,29,176,288)` 均 `inViewport=true` 且 `allSelf=true`，11 项全部可点 |

**结论：顶栏按键/面板被层叠上下文遮挡（用户所说「点了被挡住」）在 AppBar 范围内已修复，未发现任何 covered/clipped。**

## 5. 剩余缺陷清单（按严重度）

### P2-1（键盘可达性）：信息浮层 / 更多菜单打开后焦点不进面板 → **Esc 关不掉、方向键进不了菜单**

- **复现（1440×900，修复后构建）**
  1. 打开页面 → 真实点击顶栏「⋯」（`appbar-more`）→ 菜单可见 → **按 Esc → 菜单仍然打开**；
  2. 真实点击顶栏「ⓘ」（`appbar-info`）→ 浮层可见 → **按 Esc → 浮层仍然打开**；
  3. 打开「更多」后 **按 ↓ → 焦点仍在触发按钮**，菜单项不获得焦点、无高亮。
- **机器证据**
  - `seq/info/sequence.json`：步骤 3 `active={testid:"appbar-info",tag:"button",inPanel:false}`；步骤 8 `{panelOpen:true}` 而 expect=`!(panel)` → **该 seq failed=1**。
  - `seq/more_open/sequence.json`：步骤 7 `activeText:""`（触发按钮无文本）；步骤 9 按 ↓ 后 `{tag:"button", text:""}`（仍在 trigger）；步骤 12 `{menuOpen:true}` 而 expect 关闭 → **failed=1**。
  - `seq/probe-focuspath-info/sequence.json`、`seq/probe-focuspath-menu/sequence.json`：安装 `focusin` 监听后真实点击 → 日志**只有 trigger 一次 focusin，面板从未收到 focusin**；900ms 时面板 `visibility=visible`。
  - 反证（排除"Esc 未接线"）：`seq/probe-info-focus/sequence.json`、`seq/probe-menu-focus/sequence.json` —— 先对面板 `focus()`，再按 Esc → 面板正常关闭（expect 全 true）。
- **截图**：`seq/info/shots/09--info-closed-after-esc.png`（按 Esc 后浮层仍在）、`seq/more_open/shots/13--more-closed-after-esc.png`（按 Esc 后菜单仍在）、`seq/more_open/shots/10--more-arrow-down.png`（按 ↓ 后无高亮）。
- **影响**：鼠标用户可用（点外部 / 再点触发器已验关闭）；**纯键盘用户无法关闭浮层、无法用 ↑↓ 遍历 11 项菜单**，属可访问性缺陷（WCAG 2.1 键盘可达）。
- **根因推断（只读源码，未修改代码）**：`Popover.tsx` / `Menu.tsx` 在打开后的 `useEffect` 里调用 `panelRef.current?.focus()` / `focusItem()`；而 `overlayLayer.tsx` 的 `useAnchoredPanel` 首帧返回 `HIDDEN_STYLE`（`visibility:hidden`），实测 900ms 后面板为 `visible`。自动化聚焦调用发生在面板尚不可聚焦的时序窗口内（`visibility:hidden` 时 `focus()` 被浏览器静默忽略；或该次调用时 ref 尚未就绪），且**没有重试**，于是焦点留在触发器；Esc 只绑在面板自身 `onKeyDown`（`Popover.tsx:129`、`Menu.tsx:150`），焦点不在面板时收不到。面板可见后手动 `focus()` 即恢复 Esc（见上反证），与该推断一致。

- **修复建议（给 Lead，供参考）**：① 面板定位后再聚焦：在 `useAnchoredPanel` 把样式切到 `visible` 之后（例如布局 effect 末尾 / `requestAnimationFrame` 第二帧）再执行 `panel.focus()` / `focusItem(firstEnabled)`，并在聚焦失败（`document.activeElement` 仍不在面板内）时重试一次；② 不只依赖面板 `onKeyDown`：给 `Popover`/`Menu` 在 `open` 期间额外挂一个 document 级 `keydown`（只处理 Escape，且避免与面板内冒泡重复处理），这样焦点暂留在触发器时 Esc 也能关闭；③ 回归用例补一条“真实打开后 activeElement 应位于面板内 + Esc 关闭”。

### P2-2（跨区观察，命令面板/命令层，非 AppBar 控件本身）：⌘K 搜「布尔」点唯一结果 → 面板消失，无任何反馈

- **复现**：真实点击 ⌘K → 输入 `布尔` → 点击唯一结果（`model.boolean`，`state=live`）→ 命令面板直接关闭，无 toast、无新面板、界面无任何变化。
- **机器证据**：`seq/palette/sequence.json` 步骤 18–21：`query="布尔"`、`optionCount=1`、`first5[0]={id:"model.boolean",state:"live"}`；点击后 `{paletteStillOpen:false, toastCount:0}`，且同页未出现其它 overlay。
- **截图**：`seq/palette/shots/19--palette-query-boolean-full.png`（点击前）→ `22--after-boolean-click-full.png`（点击后，仅面板消失）。
- **源码线索（只读）**：`catalog.ts:724` `execute: () => openPalette("bool")`，而 `CommandPalette.run()` 在 `result.outcome==="executed"` 时 `closePalette()` —— 先开子面板又被自己关掉。**属 A4（命令面板）/命令层范围，建议 Lead 转交**，本报告只记录不判定 AppBar 控件。

### P3-A（视觉，非交互）：compact `StatusPill` 胶囊高度 8px，小于内部 16px 图标 → 描边不包裹内容

- **机器证据**：`seq/probe-status-pill-size.json`：AppBar 胶囊 `rect.h=8 / computedHeight=8px / fontSize=10px / 内部 svg 16×16 / overflow:visible`；底部状态栏胶囊同样 8px/16px。
- **截图**：`scan/04--status-pill.png`（绿色 ✓ 图标上下溢出胶囊描边）、`seq/palette/shots/05--palette-open-crop.png`（命令面板 pending 行的灰色 pill 同样被压扁）。
- **影响**：纯视觉瑕疵、不影响点击（该元素非交互）；疑似 `h-4` 在项目 token 中等于 `--space-4:8px`，与常用的 16px 假设不符，所有 `compact` pill 受影响。

### P3-B（i18n 覆盖）：切到 English 后仍有中文残留

- **证据**：`seq/more-language-en/shots/08--after-language-en-full.png` —— AppBar/菜单栏/命令栏/停靠面板标题已英文（"Untitled.aether / File Edit … / Design History / Inspector / Timeline"），但左停靠标签「特征树 / 代码」、视口操作提示、右停靠「属性 / 参数」等仍为中文。
- **影响**：语言菜单项本体 works（`lang=en` 已验证），属 i18n 覆盖不完整；建议转交文案/国际化责任人。

### P3-C（平台提示文案）：Windows 上按钮显示「⌘K」但实际快捷键是 Ctrl+K

- **证据**：`seq/probe-hotkey/sequence.json` —— Ctrl+K → `paletteOpen=true` 且 `command-palette-input` 获焦；Meta+K → `paletteOpen=false`。
- **影响**：不阻断（点按钮可用，Ctrl+K 可用）；`aria-keyshortcuts="⌘K"` 与按钮可见「⌘K」在 Windows 上会误导用户。

## 6. 未验证 / 诚实标注 unknown（不计入 §0 控件计数）

1. **headed 可见窗口下的焦点行为**未直接验证：全部证据来自 headless Chromium 的真实 CDP 输入事件；推测与 headed 一致（`visibility:hidden` 元素不可聚焦是渲染层行为），但未开可见窗口（任务禁止）。
2. **system 主题跟随深色**：仅验证 `theme-mode=system` 且 headless 系统偏好为 light；未验证 OS 切到 dark 时是否跟随。
3. **面板滚动/缩放跟随**（`useAnchoredPanel` 的 scroll/resize 重定位）：AppBar 触发器固定，未构造滚动容器/窗口 resize 场景测量重锚定。
4. **DPR>1 / 200% 缩放 / <1024px 窗口 / 触摸与触控板输入 / IME 中文输入法搜索**：均未覆盖。
5. **Tab 焦点顺序进入面板内容**：info 面板为静态文本（不可交互），菜单项设计为 `tabIndex=-1` 靠方向键；已证明方向键当前不生效（P2-1），未再验证 Tab 顺序。
6. 审查范围外（由 A2/A3/A4 负责，本报告不判定）：菜单栏、命令栏、停靠面板、状态栏、对话框的层叠体检；命令面板「布尔」行为仅作为跨区观察记录（P2-2）。
7. 说明：`?sample=plate` 示例模型经后端异步求值，少数 seq 截图（如 `seq/more-theme-dark/shots/04`）拍摄于「同步中 + 空模型」阶段，属示例加载时序，**不是 AppBar 缺陷**，也不影响本报告任何 DOM 判据（判据均取属性/文本，不依赖模型）。

## 7. 证据索引与复现命令

```
A1_appbar/
├─ scan/                 scan.json + 8 张控件裁图 + full--light.png（1440）
├─ scan_w1024/1280/1920/ 三档宽度的 scan.json（0 遮挡、无越界）
├─ click/                click.json（8 控件真实点击）+ shots/{before,after,effect,overlay}
├─ seq/
│  ├─ info/              ⌘info 浮层：打开/7 点命中/内容/↓ 开/外部关/Esc 失败
│  ├─ more_open/         更多菜单：打开/5 点+11 项命中/↓ 失败/Esc 失败/外部关/toggle
│  ├─ palette/           ⌘K：打开/输入 fillet/执行/关闭/Esc/中文查询
│  ├─ more-<11 项>/       11 个菜单项各自「点击→DOM 判据→重开看勾选」
│  ├─ roundtrips/        深色↔浅色、常规↔紧凑、三面板折叠↔展开
│  ├─ narrow-1024/1280/  窄视口下面板 inViewport + allSelf
│  ├─ probe-focuspath-*/ focusin 日志（面板从未被聚焦）
│  ├─ probe-info-focus/、probe-menu-focus/  手动 focus 后 Esc 生效（反证）
│  ├─ probe-drift/、probe-click-*/           展示型控件点击不产生文本变化
│  ├─ probe-hotkey/                          Ctrl+K vs Meta+K；两面板互斥
│  └─ probe-status-pill-size.json            胶囊 8px / 图标 16px 测量
├─ shots/dark-url-theme.png、light-url-theme.png   ?theme=dark/light 整页
└─ plans/               所有 seq 计划 JSON + 生成脚本（可重放）
```

复现（本机，独占 9461）：

```bash
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"
D=docs/evidence/gui_waves/W9/A1_appbar
node tools/ui_audit/cdp.mjs scan  --port 9461 --scope appbar --out $D/scan
node tools/ui_audit/cdp.mjs click --port 9461 --scope appbar --each-reload --after-wait 900 --out $D/click
node tools/ui_audit/cdp.mjs seq   --port 9461 --plan $D/plans/info.json     --out $D/seq/info
node tools/ui_audit/cdp.mjs seq   --port 9461 --plan $D/plans/more_open.json --out $D/seq/more_open
node tools/ui_audit/cdp.mjs seq   --port 9461 --plan $D/plans/palette.json   --out $D/seq/palette
for s in theme-light theme-dark theme-system density-compact density-regular \
         panel-left panel-right panel-timeline language-zh language-en about; do
  node tools/ui_audit/cdp.mjs seq --port 9461 --plan $D/plans/more-$s.json --out $D/seq/more-$s
done
node tools/ui_audit/cdp.mjs seq --port 9461 --plan $D/plans/roundtrips.json --out $D/seq/roundtrips
node tools/ui_audit/cdp.mjs seq --port 9461 --width 1024 --height 768 --plan $D/plans/narrow.json --out $D/seq/narrow-1024
node tools/ui_audit/cdp.mjs shot --port 9461 --url 'http://127.0.0.1:7878/?theme=dark&sample=plate' --out $D/shots/dark-url-theme.png
```

> 未修改仓库任何 `apps/`/`crates/`/`tools/` 文件；仅写入 `docs/evidence/gui_waves/W9/A1_appbar/`。
