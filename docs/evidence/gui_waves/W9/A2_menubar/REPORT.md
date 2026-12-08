# W9 · A2 — MenuBar 七菜单真实点击审查报告

- 审查对象：AETHER-CAD 顶栏菜单栏 `[data-testid=menubar]` 的 7 个菜单触发钮及其**全部**菜单项
- 构建：Lead 已修复层叠缺陷后的服务端构建（`127.0.0.1:7878`，`?theme=light&sample=plate`）
- 视口：1440×900（另做 400×700 / 300×600 边缘测试、`?theme=dark` 深色）
- 交互工具：`tools/ui_audit/cdp.mjs`（真实 CDP `Input.dispatchMouseEvent` / `Input.dispatchKeyEvent`，未使用 `el.click()`）
- 审查时间：2026-12-09
- 结论速览：**7/7 菜单触发钮 works；54 个菜单项中 40 works / 13 disabled-with-reason / 1 dead / 0 covered / 0 clipped / 0 unknown；原「面板被 commandbar/停靠区盖住」缺陷已修复（7/7 `hitsSelf=true`、`position=fixed`、portal 到 `#aether-overlay-root`）。仍存在 1 个诚实性缺陷（检查>参数）和 1 组键盘可达性缺陷（Esc/Tab/↑↓）。**

---

## 1. 统计

| 维度 | 数量 |
| --- | --- |
| 菜单触发钮 | 7 |
| 菜单项（`role=menuitem/menuitemradio`，不含 2 条 `role=separator`） | 54 |
| 其中 enabled（要求每个都真实点一次） | 41 |
| 其中 disabled（带原因） | 13 |
| 触发钮状态：works | 7 |
| 菜单项状态：works | 40 |
| 菜单项状态：disabled-with-reason | 13 |
| 菜单项状态：dead | 1（检查 > 参数） |
| 菜单项状态：covered | 0 |
| 菜单项状态：clipped | 0 |
| 菜单项状态：unknown | 0 |
| 真实点击送达（41 个 enabled 项，逐项 `elementFromPoint` 命中项本身 + click 事件送达） | 41/41 |

机器判据汇总：
- `scan/scan.json`：7 个触发钮 `visible=true`、`hitContainsSelf=true`、5/5 采样点命中自身、`fullyCovered=0`、`partiallyCovered=0`
- `click/click.json`：7 个触发钮 `delivered=true`、`blocked=0`、`deliveredWithoutVisibleEffect=0`；每次点击后面板 `overlayDiag[].hitsSelf=true`、`position=fixed`、`zIndex=40`、`inViewport=true`
- `eval_stack_dom.json`：`#aether-overlay-root` 是 `<body>` 直接子节点（bodyChildren=`["root","aether-overlay-root"]`），`position:fixed`、`z-index:40`、`pointer-events:none`、覆盖整个视口；而 `menubar` / `commandbar` / `left-dock` / `right-dock` 仍是 `position:relative; z-index:10` 的同级层叠上下文 —— 面板已不在其中，故不再被压盖。

---

## 2. 七个菜单触发钮（均 works）

| 菜单 | 触发钮 rect | 真实点击 | 打开面板 rect / 定位 | 层叠判据 | 状态 | 证据 |
| --- | --- | --- | --- | --- | --- | --- |
| 文件 | (2,33,34,12) | delivered=true | (8,49,176,124) fixed z=40 | hitsSelf=true | works | `click/click.json` `click/shots/01--menubar-file__overlay.png` |
| 编辑 | (38,33,34,12) | delivered=true | (38,49,176,148) fixed z=40 | hitsSelf=true | works | `click/shots/02--menubar-edit__overlay.png` |
| 视图 | (74,33,34,12) | delivered=true | (74,49,176,321) fixed z=40 | hitsSelf=true | works | `click/shots/03--menubar-view__overlay.png` |
| 建模 | (110,33,34,12) | delivered=true | (110,49,176,340) fixed z=40 | hitsSelf=true | works | `click/shots/04--menubar-model__overlay.png` |
| 检查 | (145,33,34,12) | delivered=true | (145,49,176,220) fixed z=40 | hitsSelf=true | works | `click/shots/05--menubar-inspect__overlay.png` |
| 交付 | (181,33,34,12) | delivered=true | (181,49,176,124) fixed z=40 | hitsSelf=true | works | `click/shots/06--menubar-deliver__overlay.png` |
| 帮助 | (217,33,34,12) | delivered=true | (217,49,176,57) fixed z=40 | hitsSelf=true | works | `click/shots/07--menubar-help__overlay.png` |

截图已逐张 `read_image` 判读：7 个面板均真实可见、完整浮在 commandbar / left-dock / right-dock / viewport 之上（如 `seq_dump2/shots/13--light-edit.png`、`21--light-view.png`、`37--light-inspect.png`、`45--light-deliver.png`、`53--light-help.png`、`04--menubar-model__overlay.png`、`01--menubar-file__overlay.png`）。

---

## 3. 逐菜单项表格（54 项全覆盖）

约定：`真实点击` 列 ✓ 表示「用 CDP 真实鼠标事件点击该项中心，且点击前 `elementFromPoint(中心)` 命中项本身（`closest('[role=menuitem]')` 非空）」；disabled 项不点（点击会以 `pointer-events:none` 穿透到菜单容器，见 §5.3）。

### 3.1 文件（5 项：3 enabled / 2 disabled）

| 项 | disabled | 真实点击 | 实际效果（机器证据） | 状态 | 证据 |
| --- | --- | --- | --- | --- | --- |
| 新建 | 是（title：「menu.new」不在 G2 命令目录中（未实现），不会假装执行） | — | 灰显 40% 透明度；点击穿透，无任何动作 | disabled-with-reason | `seq_dump2/sequence.json`(dump-file)；`probe_disabled/sequence.json` |
| 打开 | 否 | ✓ | 命令创建隐藏 `<input type=file accept=".aether,.txt,text/plain">` 并触发原生文件选择器（探针记录 `clicks:[{type:"file",accept:".aether,.txt,text/plain",display:"none"}]`）；headless 不渲染原生对话框，故无 DOM toast | works（原生选择器；headless 限制见 §7） | `probe_open_file/sequence.json`(file-probe) |
| 保存 | 否 | ✓ | 右下 toast：「已保存副本 AetherPart.aether · 402 字节」 | works | `seq_file/sequence.json`(effect-02)；`seq_file/shots/15--item-02-__.png` |
| 另存为 | 否 | ✓ | 右下 toast：「已保存副本 AetherPart.aether · 402 字节」 | works | `seq_file/sequence.json`(effect-03)；`seq_file/shots/23--item-03-___.png` |
| 设置… | 是（title：设置面板 G1 接线后可用） | — | 灰显，无动作 | disabled-with-reason | `seq_dump2/sequence.json`(dump-file) |

### 3.2 编辑（6 项：0 enabled / 6 disabled，全部带原因）

| 项 | disabled | 真实点击 | 实际效果 | 状态 | 证据 |
| --- | --- | --- | --- | --- | --- |
| 撤销 ⌘Z | 是（历史层 G4 接线后可用（undo/redo 文本事务）） | — | 灰显、`pointer-events:none`、opacity 0.4 | disabled-with-reason | `probe_disabled/sequence.json`(edit-items)；`probe_disabled/shots/15--edit-menu-open.png` |
| 重做 ⇧⌘Z | 是（同上） | — | 同上 | disabled-with-reason | 同上 |
| 剪切 ⌘X | 是（「menu.cut」不在 G2 命令目录中（未实现），不会假装执行） | — | 同上 | disabled-with-reason | 同上 |
| 复制 ⌘C | 是（「menu.copy」…） | — | 同上 | disabled-with-reason | 同上 |
| 粘贴 ⌘V | 是（「menu.paste」…） | — | 同上 | disabled-with-reason | 同上 |
| 全选 ⌘A | 是（「menu.selectAll」…） | — | 同上 | disabled-with-reason | 同上 |

### 3.3 视图（13 项：13 enabled / 0 disabled；另有 1 条 separator）

| 项 | disabled | 真实点击 | 实际效果（机器证据） | 状态 | 证据 |
| --- | --- | --- | --- | --- | --- |
| 适配视图 F | 否 | ✓ | 先「放大」使几何充满/裁切视口，再点本项 → 几何回到初始适配大小（前后截图对比） | works | `probe_view_camera/sequence.json`；`probe_view_camera/shots/05--01-zoomed-in.png`、`09--02-fit-after-zoom.png` |
| 放大 | 否 | ✓ | 视口几何明显放大（截图对比） | works | `seq_view/sequence.json`(item-02)；`seq_view/shots/15--item-02-__.png` |
| 缩小 | 否 | ✓ | 视口几何明显缩小（截图对比） | works | `seq_view/shots/23--item-03-__.png` |
| 前视 1 | 否 | ✓ | 视口 HUD 变为「前视 · 透视」，方向立方高亮「前」 | works | `probe_view_orient/sequence.json`(after-front)；`seq_view/shots/31--item-04-___1.png` |
| 顶视 2 | 否 | ✓ | 视口 HUD 变为「顶视 · 透视」 | works | `probe_view_orient/sequence.json`(after-top) |
| 右视 3 | 否 | ✓ | 视口 HUD 变为「右视 · 透视」 | works | `probe_view_orient/sequence.json`(after-right) |
| 等轴测 4 | 否 | ✓ | 从「前视」切回「等轴测 · 透视」，立方标签恢复「前/右/顶」 | works | `probe_view_orient/sequence.json`(after-iso) |
| 线框 | 否 | ✓ | 视口切换到线框渲染（截图可见边线） | works | `seq_view/shots/63--item-08-__.png` |
| 剖切 X | 否 | ✓ | 视口左下出现「可视剪裁（临时）Z 轴 翻转 13.20 mm」控件条 | works | `seq_view/shots/71--item-09-___X.png` |
| 重置视图 | 否 | ✓ | 从「前视」恢复默认等轴测视角（截图对比） | works | `probe_view_camera/shots/18--04-reset-view.png` |
| 设计历史面板 | 否 | ✓ | 左停靠区宽度 280 → 28（折叠成图标栏） | works | `seq_view/sequence.json`(effect-11)；`seq_view/shots/87--item-11-______.png` |
| 属性检查器面板 | 否 | ✓ | 右停靠区宽度 320 → 28（折叠） | works | `seq_view/sequence.json`(effect-12) |
| 时间线面板 | 否 | ✓ | 底部 `panel-slot-bottom` 消失、两侧 dock 高度 692→758（底部折叠） | works | `seq_view/sequence.json`(effect-13) |

### 3.4 建模（14 项：13 enabled / 1 disabled）

| 项 | disabled | 真实点击 | 实际效果（机器证据） | 状态 | 证据 |
| --- | --- | --- | --- | --- | --- |
| 草图 | 是（「model.sketch」不在 G2 命令目录中（未实现），不会假装执行） | — | 灰显，无动作 | disabled-with-reason | `seq_dump2/sequence.json`(dump-model) |
| 拉伸 | 否 | ✓ | toast「已插入 DSL 片段 已插入 extrude_1（extrude），正在求值…」 | works | `seq_model/sequence.json`(effect-01) |
| 旋转 | 否 | ✓ | toast 插入 `revolve_1（revolve）` | works | `seq_model/sequence.json`(effect-02) |
| 布尔 B | 否 | ✓ | 打开「命令面板」对话框（`role=dialog aria-label=命令面板`，搜索「布尔…（并/减/交）」） | works | `seq_model/sequence.json`(effect-03)；`after-03 dialogs=1` |
| 打孔 H | 否 | ✓（独立复跑） | toast 插入 `drill_hole_1（drill_hole）` | works | `seq_model_retry/sequence.json`(effect-hole) |
| 抽壳 ⇧S | 否 | ✓ | toast 插入 `shell_1（shell）`，附「shell 已知缺陷：局部壁厚不可行时仍返回成功（05 §3.3）」 | works | `seq_model/sequence.json`(effect-05) |
| 圆角 R | 否 | ✓ | toast 插入 `fillet_1（fillet）` | works | `seq_model/sequence.json`(effect-06) |
| 倒角 C | 否 | ✓ | toast 插入 `chamfer_1（chamfer）` | works | `seq_model/sequence.json`(effect-07) |
| 阵列 P | 否 | ✓ | 打开「命令面板」对话框（搜索「阵列…（线性/圆周）」） | works | `seq_model/sequence.json`(effect-08) |
| 镜像 M | 否 | ✓（独立复跑） | toast 插入 `mirror_1（mirror）` | works | `seq_model_retry/sequence.json`(effect-mirror) |
| 曲面 N | 否 | ✓ | toast 插入 `nurbs_patch_1（nurbs_patch）` + 实验性声明 | works | `seq_model/sequence.json`(effect-10) |
| 齿轮 ⇧G | 否 | ✓ | toast 插入 `gear_1（gear）` + 口径声明 | works | `seq_model/sequence.json`(effect-11) |
| 螺纹 ⇧T | 否 | ✓ | toast 插入 `thread_1（thread）` + 口径声明 | works | `seq_model/sequence.json`(effect-12) |
| 重建 | 否 | ✓ | 触发一次新的后端求值请求：`POST /api/evaluate`（点击后新增 resource 条目，2879ms / 15ms；无 toast 属设计内） | works | `probe_rebuild/sequence.json`(baseline→after) |

### 3.5 检查（9 项：5 enabled / 4 disabled）

| 项 | disabled | 真实点击 | 实际效果（机器证据） | 状态 | 证据 |
| --- | --- | --- | --- | --- | --- |
| 测量 ⇧M | 否 | ✓ | 进入测量模式：视口提示条「测量：点选 2 点=距离，第 3 点=角度…Esc 结束（网格精度）。」，工具按钮高亮 | works | `probe_measure/sequence.json`(measure-effect)；`probe_measure/shots/08--02-measure-mode-on.png` |
| 参数 | 否 | ✓ | **无任何可见结果**：右侧「属性/参数」内页不变（预置为「参数」时点击后仍「参数」；预置为「属性」时点击后仍「属性」），无 toast/dialog，`bodyTextLen` 前后均 1622 | **dead** | `probe_inspect_params2/sequence.json`；`one/one_inspect_参数/sequence.json` |
| 质量 | 否 | ✓ | toast「质量属性（步 4）体积 112787.26 mm³ · 表面积 24804.66 mm² · 质心 (60, 40, 6) mm · 密度/惯量需 G5 检查器接线…」 | works | `one/one_inspect_质量/sequence.json`；`one/one_inspect_质量/shots/09--effect-inspect-__.png` |
| 体积 | 否 | ✓ | 同上 toast（真实质量属性数值） | works | `one/one_inspect_体积/sequence.json` |
| 面积 | 否 | ✓ | 同上 toast（真实质量属性数值） | works | `one/one_inspect_面积/sequence.json` |
| 材料 | 是（属性检查器 G5 接线后可用） | — | 灰显，无动作 | disabled-with-reason | `seq_dump2/sequence.json`(dump-inspect) |
| 公差 | 是（属性检查器 G5 接线后可用） | — | 灰显，无动作 | disabled-with-reason | 同上 |
| 干涉检查 I | 是（干涉检查为 library-only（05 §4.5），产品通道未接线） | — | 灰显，无动作 | disabled-with-reason | 同上 |
| DFM 检查 D | 是（MCP 网关 G6（/api/mcp 29 工具）接线后可用） | — | 灰显，无动作 | disabled-with-reason | 同上 |

### 3.6 交付（5 项：5 enabled / 0 disabled）

| 项 | disabled | 真实点击 | 实际效果（机器证据） | 状态 | 证据 |
| --- | --- | --- | --- | --- | --- |
| 导出 E | 否 | ✓ | 右下 toast「导出完成 AetherPart_stp.stp · 34562 字节」 | works | `one/one_deliver_导出/sequence.json`；`.../shots/09--effect-deliver-__.png` |
| 导入 | 否 | ✓ | 打开「导入」对话框（导入向导：接受 .stp/.step/.igs/.iges/.dxf，按钮「选择文件」） | works | `seq_deliver/sequence.json`(effect-02)；`seq_deliver/shots/15--item-02-__.png` |
| 图纸 ⇧E | 否 | ✓（独立复跑） | 打开「交付中心」对话框（导出参数、STEP/IGES/STL/图纸 DXF/SVG 状态四态） | works | `one/one_deliver_图纸/sequence.json`；`.../shots/09--effect-deliver-__.png` |
| 诊断中心 | 否 | ✓ | 打开「诊断中心」对话框（诚实性图例） | works | `seq_deliver/sequence.json`(effect-04) |
| 能力清单 | 否 | ✓（独立复跑） | 打开「能力清单」对话框（服务端实时 tools/list · 29 个工具） | works | `one/one_deliver_能力清单/sequence.json`；`.../shots/09--effect-deliver-____.png` |

### 3.7 帮助（2 项：2 enabled / 0 disabled；另有 1 条 separator）

| 项 | disabled | 真实点击 | 实际效果（机器证据） | 状态 | 证据 |
| --- | --- | --- | --- | --- | --- |
| 键盘快捷键 | 否 | ✓ | 打开「键盘快捷键」对话框（含「需接线/不可用」原因列） | works | `seq_help/sequence.json`(effect-01)；`seq_help/shots/07--item-01-_____.png` |
| 关于 AETHER-CAD | 否 | ✓（独立复跑） | 右下 toast「关于 AETHER-CAD 离线参数化 CAD 工作台」 | works | `one/one_help_关于/sequence.json`；`.../shots/09--effect-help-__.png` |

---

## 4. 边界情况

| 场景 | 实测结果 | 判定 | 证据 |
| --- | --- | --- | --- |
| 菜单打开时点击另一个菜单钮 | 正确切换：仅新菜单存在（`menus=["编辑"]`），旧触发钮 `aria-expanded=false`、新为 `true` | works | `probe_edge_keys/sequence.json`(switch-result)；`probe_edge_keys/shots/13--light-switch-file-to-edit.png` |
| 点击菜单外部 | 关闭菜单（7 次「neutral click → `[role=menu]` 数量为 0」全部成立） | works | `seq_dump2/sequence.json`（closed-* 的 expect 全为 true） |
| 点击菜单项后焦点归还 | 焦点回到对应菜单触发钮（`active=button menubar-*`） | works | `seq_file/sequence.json`(effect/after) |
| Esc 关闭菜单 | **不关闭**：鼠标打开/键盘打开后焦点都停在触发钮，按 Esc 后面板仍在（`menus=1`、`aria-expanded=true`，截图中面板仍在） | **缺陷（中）** | `probe_kbd_focus2/sequence.json`(C/D/E)；`probe_kbd_focus2/shots/17--after-kbd-esc.png`；`probe_edge_keys/sequence.json`(after-esc-1/2) |
| Tab 关闭菜单并归还焦点 | **不关闭**：焦点跳到下一个菜单触发钮（`menubar-model`），菜单仍开（`menus=1`） | **缺陷（中）** | `probe_edge_keys/sequence.json`(after-tab) |
| 菜单打开后 ↑/↓ 导航菜单项 | **不可达**：焦点从未进入菜单，↑/↓ 无效果（active 仍为触发钮） | **缺陷（中，同源）** | `probe_kbd_focus2/sequence.json`(D-after-arrow) |
| 帮助菜单（最靠右）视口右边缘裁切 | 1440 视口：rect(217,49,176,57)，right=393 ≪ 1440；400 视口：right=392<400；300 视口：被夹取为 left=116、right=292<300。均 `insideViewport=true`、`hitsSelf=true`，无裁切 | works（无 clipped） | `probe_edge_keys/sequence.json`(help-open)；`probe_narrow_w400/*`；`probe_narrow_w300/*`；`probe_narrow_w400/shots/06--narrow-help.png` |
| 交付菜单在 400 视口 | rect(181,49,176,124)，right=357<400，`insideViewport=true`、`hitsSelf=true` | works | `probe_narrow_w400/sequence.json`(narrow-deliver-panel) |
| 深色主题 2 个菜单 | `?theme=dark`：文件菜单 rect(8,49,176,124)、建模 rect(110,49,176,340)，`position=fixed`、`z=40`、`hitsSelf=true`；面板 bg `rgba(44,44,46,0.96)`、文字 `rgb(245,245,247)`，清晰可见 | works | `probe_dark/sequence.json`；`probe_dark/shots/06--dark-file-menu.png`、`12--dark-model-menu.png` |
| 模态对话框打开时点菜单钮 | 命令面板/导入向导等 `role=dialog` 打开后，菜单钮点击被模态层拦截（`delivered=false`） | 预期行为（非缺陷） | `seq_model/sequence.json`(click-25 delivered=false) |
| disabled 项被点击 | 项本身 `pointer-events:none`、opacity 0.4；点击穿透到菜单容器，菜单保持打开、无任何命令执行 | 预期行为（诚实） | `probe_disabled/sequence.json`(disabled-item/after-disabled-click) |

---

## 5. 剩余缺陷（按严重度）

### D1【中】菜单键盘可达性失效：Esc 不关闭菜单、Tab 不关闭、↑/↓ 无法进入菜单项

- 现象：任意菜单打开后，键盘焦点仍停在触发钮。按 `Esc` 菜单不关闭；按 `Tab` 焦点跳到下一个菜单触发钮而菜单保持打开；按 `↑/↓` 无任何反应（无法在菜单项间移动）。菜单项只能靠鼠标点。
- 复现（真实输入事件）：
  1. 真实点击「文件」触发钮 → 面板打开（`menus=1`，`active=button:menubar-file:menuitem`）
  2. 真实按 `Esc` → `menus=1`、`aria-expanded=true`，截图面板仍在
  3. 再点「文件」关闭后按 `Enter` 重新打开 → 焦点仍在触发钮；按 `Esc` 同样不关闭
  4. 打开「视图」后按 `Tab` → `menus=1`，焦点变为 `menubar-model`
- 机器证据：`probe_kbd_focus2/sequence.json`（C-kbd-open / D-after-arrow / E-kbd-esc）、`probe_edge_keys/sequence.json`（after-esc-1/2、after-tab）；截图 `probe_kbd_focus2/shots/17--after-kbd-esc.png`（Esc 后菜单仍可见）、`probe_edge_keys/shots/13--light-switch-file-to-edit.png`。
- 代码线索（仅定位、不修改）：`Menu.tsx` 把 `Escape/Tab/↑/↓` 处理器绑在面板 `div[role=menu]` 上（`onMenuKeyDown`），而面板打开时焦点并未进入面板；`MenuBar.tsx` 的 `onBarKeyDown` 在 `openCategory !== null` 时直接 `return`，于是 Esc 落在触发钮上时两者都不处理。`Menu.tsx` 注释承诺「Esc closes and returns focus to the trigger / ↑↓ move over enabled items」，与实际行为不符。

### D2【中】检查 > 参数 是「看着可用、点了没反应」的死项（诚实性缺陷）

- 现象：菜单项 enabled（非灰显、无 title 原因），真实点击后无 toast、无对话框、无面板可见变化；右侧「属性/参数」内页不会切到「参数」，也不会从「参数」切回「属性」。
- 复现：
  1. 打开「检查」菜单（面板 rect(145,49,176,220)）
  2. 真实点击「参数」项（中心 233,87，点击前 `elementFromPoint` 命中该项本身）
  3. 观察：`bodyTextLen` 1622→1622，无 toast/dialog；`[role=tab]` 选中态不变（预置「参数」仍「参数」，预置「属性」仍「属性」）
- 机器证据：`probe_inspect_params2/sequence.json`（inner-tabs-before / inner-tabs-after-check-params 均为 属性 selected=true）、`one/one_inspect_参数/sequence.json`（effect：dialogs=[]、toasts=[]、len 不变）。
- 代码线索（仅定位）：`WorkbenchRuntime.tsx` 的 `openParameterPanel()` 只做 `setDockCollapsed("right", false)` + `setActivePanelTab("right","inspector")`；默认布局下右停靠已展开且 `inspector` 已是激活页，因此没有可见结果，也没有切换 InspectorPanel 内部的「属性/参数」页签。

### D3【低 · 环境限制，非产品缺陷】文件 > 打开 在 headless 下无 DOM 反馈

- 现象：真实点击「打开」后页面无 toast/对话框。已用页面侧探针证明命令确实创建并点击了 `<input type=file accept=".aether,.txt,text/plain">`（原生文件选择器），这是平台原生 UI，headless Chromium 不渲染，因此无法用 DOM 判据验证。**不是死控件**，桌面窗口下应弹出系统文件对话框。
- 证据：`probe_open_file/sequence.json`（`file-probe.probe.clicks`）。

---

## 6. 修复确认（W9 原始缺陷：面板被后续层叠上下文整块盖住）

| 判据 | 结果 |
| --- | --- |
| 面板挂载位置 | `#aether-overlay-root` 为 `<body>` 直接子节点（`bodyChildren=["root","aether-overlay-root"]`），面板不在 `menubar`(z=10) 层叠上下文内 |
| 面板定位 | 7/7 `position=fixed`、`zIndex=40`、`transform=none`、`opacity=1`、`visibility=visible` |
| 面板可点（`elementFromPoint` 命中面板自身） | 7/7 `hitsSelf=true`；深色 2/2；窄视口 3/3 |
| 面板中心最上层元素链 | `… → div[role=menu/…] (fixed, z=40, pointer-events:auto) → div (fixed, z=40, pointer-events:none = overlay root) → body → html`，**不再出现** commandbar / left-dock / right-dock |
| 视口内 | 7/7 `inViewport=true`；帮助菜单在 1440/400/300 视口均被夹取在视口内、无右缘裁切 |
| 截图判读 | 浅色 7 个菜单、深色 2 个菜单、窄视口 2 个菜单全部真实可见、完整无遮挡、无裁剪 |

结论：**「点顶栏看起来没反应 / 被挡住」的层叠缺陷已修复**，本审查范围内未发现任何 `covered` 或 `clipped`。

---

## 7. 未能验证 / 限制说明

1. **原生 UI**：文件「打开」、交付「导入/图纸」对话框内的「选择文件」按钮会调用原生文件选择器，headless 无法渲染系统对话框，只验证到「选择器被触发」；未验证选择文件后的导入成功路径。
2. **落盘副作用**：保存/另存为/导出返回成功 toast 与字节数，但未校验实际写入磁盘的文件内容（超出本分区范围）。
3. **重建（重建=后端重新求值）**：无 toast 属设计，用新增 `POST /api/evaluate` 资源条目判定执行；未校验求值结果数值。
4. **3D 相机**：视图命令以 HUD 标签、方向立方、几何像素变化为判据，无相机数值 API 可读。
5. **参数项的产品意图**：D2 依据「项标签=参数 + 命令行注释 + 宿主实现」判定为 no-op；若产品对 G5 的预期是别的载体（如独立参数面板），需 Lead 确认，但「点击无任何结果」这一事实已由机器证据固定。
6. **一次环境抖动（非缺陷）**：首轮批量检查菜单脚本中曾出现一次样例模型未加载（`bodyTextLen=850`、树空），导致两项 hit 校验落空；改为每项独立 fresh-page 复跑后 41/41 全部命中通过，判定为 `?sample=plate` 加载抖动（疑与多代理并发压测 7878 有关），与菜单无关。

---

## 8. 证据索引（均在 `docs/evidence/gui_waves/W9/A2_menubar/`）

| 目录/文件 | 内容 |
| --- | --- |
| `scan/scan.json` | 7 个触发钮枚举 + `elementFromPoint` 命中证据（5 点采样全中） |
| `click/click.json` | 7 个触发钮真实点击：`delivered`、`overlayDiag`(rect/position/z-index/hitsSelf)、前/后/效果/overlay 截图 |
| `click/shots/*__overlay.png` | 每个菜单打开后的全屏截图 |
| `seq_dump2/sequence.json` + `shots/light-*.png` | 7 个菜单的完整项清单（文本/disabled/title/rect）与浅色菜单截图 |
| `seq_file/`、`seq_view/`、`seq_model/`、`seq_model_retry/`、`seq_inspect/`、`seq_deliver/`、`seq_help/` | 各菜单 enabled 项真实点击序列（hit 校验 + effect + 截图） |
| `one/<菜单>_<项>/` | 对批量脚本未覆盖/受干扰的项做 fresh-page 独立复跑（参数、质量、体积、面积、图纸、能力清单、导出、关于） |
| `probe_open_file/`、`probe_disabled/`、`probe_dark/`、`probe_edge_keys/`、`probe_kbd_focus2/`、`probe_kbd_focus/`、`probe_narrow_w400/`、`probe_narrow_w300/`、`probe_inspect_params2/`、`probe_measure/`、`probe_view_camera/`、`probe_view_orient/`、`probe_rebuild/`、`probe_rightdock/`、`probe_inspect_shift*/` | 边界/深色/窄视口/键盘/参数/相机/重建 专项探针 |
| `eval_stack_dom.json` | overlay root 与 menubar/commandbar/docks 层叠 DOM 事实 |
| `plans/` | 全部 seq 计划副本、生成脚本（`gen_plans.py`、`gen_retry.py`）、探针 JS |
