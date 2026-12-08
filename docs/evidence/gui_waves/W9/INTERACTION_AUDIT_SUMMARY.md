# W9 · 顶栏交互真实审查总汇（Lead）

日期：2026-12-09 · 分支：master · 审查对象：`target/release/aether-app.exe --serve 7878 --ui`
（内嵌 `apps/workbench-ui/dist`）+ Chrome `--app` 窗口。

用户原始诉求：**「实际点击每一个顶栏按键都会被挡住，为了诸如此类的问题，派子代理真实全面交互并逐个截图审查」**。
本文件汇总 4 个分区子代理（A1–A4）的真实交互结果、缺陷处置与复验证据；根因/修复细节见
[`DEFECT_REPORT.md`](DEFECT_REPORT.md)，审查口径见 [`AUDIT_PROTOCOL.md`](AUDIT_PROTOCOL.md)。

## 1. 结论摘要

1. **根因已证实并修复**：顶栏三行是 `z-index:10` 的层叠上下文，`Popover/Menu/Select` 的面板
   作为其 `absolute` 子节点被关在该上下文内（`z-popover:40` 只对内生效），被 DOM 顺序更靠后的
   `commandbar` / `left-dock` / `right-dock` 整块盖住 —— 面板「DOM 里打开了，用户看不见也点不到」。
   修复方式：新增 `#aether-overlay-root` 浮层宿主 + `OverlayPortal` + `useAnchoredPanel`，
   面板 portal 到 body 层、`position:fixed` 由触发器实时 rect 计算。修复后所有顶栏面板
   `position=fixed / z=40 / hitsSelf=true`，且在真实窗口用 OS 级鼠标点击逐项验证可用。
2. **审查共发现 9 类缺陷**（顶栏遮挡根因 + 5 个交互/诚实缺陷 + 3 处同类遮挡），
   **全部已修复、加回归测试并在最终构建上实机复验**，见 §4。
3. **无 `covered` / `clipped` 残留**：A1–A4 合计 44 个顶栏控件 + 视口/停靠/状态栏控件逐一真实点击，
   命中判定（`elementFromPoint` / `hitsSelf` / `hitContainsSelf`）0 遮挡、0 裁切。
4. 机器判据（最终构建 `index-CEBK9Qyi.js`）：`tsc --noEmit` 0 错误、`vitest run` **551/551**（66 文件）、
   `wp_i5_offline_ui` **8/8**、bundle/manifest 一致；真实窗口（175% 缩放、最大化）OS 级点击 5/5 送达。

## 2. 审查方法（可复现）

统一驱动 `tools/ui_audit/cdp.mjs`（零 npm 依赖，Node 24 全局 `fetch`/`WebSocket`）：

- `scan`：枚举交互控件并对自身像素做 5 点命中采样（`elementFromPoint` / `occluderChain`）；
- `click`：CDP **真实输入事件**（`mouseMoved→mousePressed→mouseReleased`）逐控件点击，记录事件路径、
  DOM 前后 diff、面板层叠诊断（`overlayDiag[].hitsSelf` + `topmostChain`）、前后/效果/面板截图；
- `seq`：JSON 脚本化复合交互（打开→截图→点条目→`expect` 断言）；
- `--real-pointer`：Windows `SendInput` OS 级点击 + `:hover` 链坐标校验（Lead 在真实窗口执行）。

截图/JSON 证据在各代理目录（大体积原始截图未入库，见 §6 复现方式）。

## 3. 分区结果

| 代理 | 覆盖 | 状态计数 | 缺陷 |
| --- | --- | --- | --- |
| **A1 AppBar** | 9 个控件（brand/document/status/latency/⌘K/info/more）+ ⌘K 面板（86 命令）/info popover/更多菜单 11 项逐项 | works **9**；disabled 0；dead 0；covered **0**；clipped **0**；unknown 0 | P2-1 焦点（→R1）、P2-2 面板「布尔」父项静默（→R5）、P3-A 胶囊 8px、P3-B 英文残留、P3-C ⌘/Ctrl（D-050，非缺陷） |
| **A2 MenuBar** | 7 个触发钮 + 54 个菜单项（41 enabled 全部逐项真实点击、13 disabled 有原因） | works **47**；disabled-with-reason **13**；dead **1**（检查>参数）→R4；covered/clipped 0 | D1 焦点（→R1）、D2 参数死项（→R4）、D3 原生文件选择器 headless 不渲染（环境） |
| **A3 CommandBar** | 19 个控件（4 stage + 14 命令 + 折叠）+ 5 档视口宽度（1440/1280/1152/1024/960） | works **11**；disabled-with-reason **2**；dead **6**（6 个建模命令 DSL 422）→R2；covered/clipped 0 | D1 DSL 422（→R2）、D2 误报连接失败（→R3）、D3 stage 仅状态位（记录）、O1 960 宽视口被压（记录） |
| **A4 面板/视口/HUD/对话框** | 7 组 scan（shell 215 / left 57 / right 22 / timeline 28 / status 10 / viewport 39 / dark 157）+ 17 份 seq 计划（左/右 dock、时间线、ViewCube/HUD、命令面板、4 类对话框、层叠体检） | works **48**；disabled-with-reason **12**；disabled-without-reason **4**（dock 过滤/刷新）→P-fix；covered **17**（视口工具条）→F1/F2；clipped **2**（右键菜单）→F3；dead **1**（仅键盘=旧构建焦点）→R1；unknown 5 | P1-1 HUD 工具条被命令行覆盖（→F1/F2）、P1-2 右键菜单未 portal（→F3）、P2 焦点（旧构建，→R1）、P2 dock 禁用无原因（→P-fix）、P3 树失败节点残留、P3 ViewCube 背面遮挡 |

明细表格与截图证据：`A1_appbar/REPORT.md`、`A2_menubar/REPORT.md`、`A3_commandbar/REPORT.md`、
`A4_panels/REPORT.md`。

## 4. 缺陷处置

| 编号 | 缺陷 | 状态 | 修复/证据 |
| --- | --- | --- | --- |
| C0 | 顶栏浮层被后续层叠上下文盖住（用户报告） | **已修复** | `overlayLayer.tsx` + 三处 primitive portal；`verify_fix/`（hitsSelf=true）、`realwindow/`（OS 点击+菜单可见+主题切换端到端） |
| R1 | 回归：浮层首帧 `visibility:hidden` 使自动聚焦失败 → Esc/↑↓ 失效 | **已修复** | 首帧 `opacity:0`（可聚焦）；`overlayLayer.test.tsx` 断言；待最终构建实机复验 |
| R2 | 6 个建模命令生成非法 DSL（`let b = a \|> op()`）→ 内核 422 | **已修复** | `findLastPipeline` + `appendPipelineStep`；内核实测 422 vs 200（`probe_kernel_dsl.py`）；`dsl.test.ts` 改追加语义 |
| R3 | 内核 4xx 被误报「连接失败」 | **已修复** | `cadStore.syncWithBackend` 按 `normalizeAetherError` 分类，4xx/jsonrpc/refused → 保持 live |
| R4 | 菜单「检查>参数」死项（点了无任何反应） | **已修复** | `inspector/store/tabStore.ts` 频道 + InspectorPanel 订阅 + host `requestTab("params")`；组件级测试 |
| R5 | ⌘K 面板「布尔…（并/减/交）」静默关闭 | **已修复** | `CommandPalette.run()` 检测命令是否重新发布面板；保留并收窄查询；集成测试 |
| F1 | 视口左下工具条 17 按钮被命令行整块覆盖（A4-P1-1） | **已修复** | `--viewport-line-editor-offset:30px` 把 HUD 工具条抬到命令行上方；实机 `hitSelf` 全 true、点「测量」激活 |
| F2 | `.hit-area::after` 热区逃逸：一个按钮的隐形扩热区盖住整条工具条，点「选择」却激活「适配」（A4 跟进） | **已修复** | `.hit-area { position: relative }` 让扩热区回到控件自身；`elementFromPoint` 映射恢复、点击命中正确按钮 |
| F3 | 视口右键菜单未 portal：被 `overflow:hidden` 裁切 + 被命令行覆盖（A4-P1-2） | **已修复** | 改 `OverlayPortal` + `position:fixed` + 视口夹取；边缘打开 `inViewport=true / hitsSelf=true` |
| P-fix | 状态胶囊 8px 挤压 16px 图标；dock 过滤/刷新禁用无原因；960px 未折叠；nurbs 默认控制网不可行 | **已修复** | pill `h-6/h-7`；disabled 保留指针事件 + title 原因；折叠阈值 `<=960`；nurbs 3×3 控制网 |

**验证汇总**（最终构建 `index-CEBK9Qyi.js`，全部机器判据见 `verify_final/`）：

- 顶栏 32 个可选控件真实点击 **32/32 delivered**，0 blocked；面板 `hitsSelf` 全 true；
- 键盘：打开菜单焦点进面板、↓ 移动、Esc 关闭归还焦点（AppBar 与菜单栏均通过）；
- 6 个建模命令各自在干净示例上真实点击：hole/fillet/shell/chamfer/mirror 均 **5/6 步**、
  surface **5/7 步**，`backend=live`、无错误横幅；
- 422 场景：横幅显示内核原因，胶囊保持 `LIVE`，正文不再出现「连接失败」；
- 检查>参数 → `参数` tab `aria-selected=true`；⌘K「布尔」→ 面板保持并出现并/减/交三项；
- 视口 14 个工具按钮 `hitSelf` 全 true；右键菜单边缘打开全可见可点；960px 自动折叠（视口区 904px）；
- 真实窗口（175% 缩放、最大化）OS 级点击 5/5 送达，菜单可见、OS 点「深色」端到端生效。

非缺陷记录：A1-P3-C（macOS 符号语言属 D-050 设计决策）、A3-D3（stage 目前只是上下文位）、
A2-D3/原生文件选择器（headless 限制）。

## 5. 遗留 P2/P3（不阻断验收，已记录）

1. P3-B：切换 English 后部分面板标题仍为中文（i18n 字典未全量合并）。
2. A3-D3：stage 切换只改状态属性与高亮，未驱动视口/面板内容。
3. P3：特征树「求值失败」节点在回滚到最近好步后仍保留（lastError 未随回滚清除）。
4. P3：ViewCube 后/左/底三面 `role=button` 但被前向面几何遮挡（3D 语义正常，建议对背面 aria-hidden）。
5. A4 未验证项：画布点选面/边在 headless 下 2 次 0 选中（需复测）；框选 Alt+拖拽；原生文件选择器系统对话框。
6. ViewCube 拖拽、剖切上限、测量清除按钮等 G3/G6 既有 P2（见 `docs/GUI_OVERHAUL_REPORT.md §7`）。

## 6. 证据索引与复现

| 路径 | 内容 |
| --- | --- |
| `W9/AUDIT_PROTOCOL.md` | 审查口径 / 状态词表 / 工具用法 |
| `W9/DEFECT_REPORT.md` | 根因、修复、机器判据（含修复前/后对照表） |
| `W9/A1_appbar/` `W9/A2_menubar/` `W9/A3_commandbar/` `W9/A4_panels/` | 各代理 REPORT.md + 原始 scan/click/seq/shots |
| `W9/click_topbars_1440/` | 修复前 32 控件真实点击基线（含「菜单不可见」截图） |
| `W9/verify_fix/` | 修复后 headless 复验 |
| `W9/verify_final/` | **最终构建**逐项复验：6 命令、焦点、参数、⌘K 布尔、422、右键菜单、HUD、顶栏 32 点击、5 档宽度扫描 |
| `W9/realwindow/`、`W9/realwindow_final/` | 真实窗口（175% 缩放、最大化）+ OS 指针验证（菜单可见、焦点进菜单、主题切换端到端） |
| `W9/key_shots/` | 8 张关键截图（修复前菜单不可见 → 修复后可见 → 真实窗口 → HUD/右键菜单） |
| `tools/ui_audit/` | 审查驱动 `cdp.mjs`、`os_click.ps1`、`plans/*.json`、`verify_final.sh` |

复现：启动 `target/release/aether-app.exe --serve 7878 --ui`，然后
`node tools/ui_audit/cdp.mjs click --scope appbar,menubar,commandbar --out <dir>`（详见协议文件）。
原始批量截图体积约 120 MB，未入库以保证仓库精简；报告内的关键截图已随条目引用（工作区可查）。
