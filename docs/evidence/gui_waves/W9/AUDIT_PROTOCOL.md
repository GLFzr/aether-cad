# W9 · 顶栏交互真实审查协议（Lead → 子代理）

状态：**进行中**（Lead 已定位根因并提交修复；本文件是分区审查的统一口径）

## 0. 背景（用户现场缺陷）

用户报告：**「实际点击每一个顶栏按键都会被挡住」**。

Lead 用真实 Chromium + CDP 复现并定位到根因（机器证据见
`docs/evidence/gui_waves/W9/menu_probe*/`、`menu_probe2/`）：

| 控件 | 打开的面板 rect | `elementFromPoint` 命中的元素 | 结论 |
| --- | --- | --- | --- |
| 菜单栏「文件」 | (2,47,176,124) | `right-dock` 内的 `empty-state` | 面板可见性=visible，但被右侧停靠区盖住 |
| AppBar「更多」 | (1260,27,176,288) | `right-dock` 内的 `empty-state` | 同上 |
| AppBar「信息」 | (1142,27,268,108) | `commandbar` 内的 div | 被命令栏盖住 |
| 菜单栏「文件」在命令栏区域 | y 52–96 | `commandbar` 内的 div | 被命令栏盖住 |

根因：`Popover`/`Menu`/`Select` 把面板渲染为触发器的 `absolute` 子节点，
`z-popover`(40) 只在**最近层叠上下文内部**有效；顶栏是
`position:relative; z-index:10`（`z-chrome`）的层叠上下文，因此在它之后出现的
同级层叠上下文（`commandbar`、`left-dock`/`right-dock`/`bottom-dock`，同为 10）
会把整个面板盖住 —— 面板「打开了、但看不见也点不到」。

修复：新增 `apps/workbench-ui/src/components/primitives/overlayLayer.tsx`，
`Popover`/`Menu`/`Select` 的面板改为 **portal 到 `<body>` 下的 `#aether-overlay-root`**，
`position: fixed` 由触发器实时 rect 计算（滚动/缩放跟随、翻转、夹取视口），
`z-index: var(--z-popover)`。回归测试 `overlayLayer.test.tsx`。

## 1. 本协议要回答的问题

1. 修复后，**每个**顶栏控件在真实点击下是否真的产生用户可见、可交互的结果？
2. 是否还存在**同类层叠/遮挡/裁剪**缺陷（不限于顶栏）？
3. 是否有「看起来能点、点了没反应」的死控件（诚实性缺陷）？

## 2. 工具（唯一允许的交互手段）

`tools/ui_audit/cdp.mjs`（Node 24 全局 WebSocket，无 npm 依赖）。**不要**用
`el.click()` 冒充点击；必须走真实输入事件（CDP `Input.dispatchMouseEvent`，
或 `--real-pointer` 的 OS 级 SendInput）。

```bash
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"
NODE=node   # 上面的 PATH 里

# 枚举 + 命中测试（elementFromPoint 证据）
node tools/ui_audit/cdp.mjs scan --port <PORT> --scope appbar,menubar,commandbar \
  --out docs/evidence/gui_waves/W9/<你的目录>/scan

# 逐个真实点击 + 前/后/效果截图 + 面板堆叠诊断
node tools/ui_audit/cdp.mjs click --port <PORT> --scope appbar,menubar \
  --out docs/evidence/gui_waves/W9/<你的目录>/click --each-reload --after-wait 800

# 指定控件（逗号分隔 testid）
node tools/ui_audit/cdp.mjs click ... --only appbar-info,appbar-more

# 单页截图 / 任意页面内表达式
node tools/ui_audit/cdp.mjs shot --port <PORT> --out <file.png>
node tools/ui_audit/cdp.mjs eval --port <PORT> --js 'document.title'
```

产出中关键字段：

- `scan.json` → `controls[].hitContainsSelf`（false = 控件中心被别的元素占用）、
  `occluderChain`（谁盖的、z-index/pointer-events）、`pointsContained`（5 点采样）。
- `click.json` → `results[].click.delivered`（事件是否到达控件）、
  `sigDelta`（DOM 变化）、`overlayDiag[]`（打开的面板 rect / opacity / z-index /
  `hitsSelf` / `topmostChain` = 面板中心命中的元素链）、`overlayScreenshot`。
- `shots/<NN>--<testid>__{before,after,effect,overlay}.png`。

**判定 `overlayDiag[].hitsSelf === true`** 是「面板真的在最上层、可点」的机器判据；
`false` 即遮挡缺陷，必须记录 `topmostChain`。

## 3. 通过判据（每个控件）

对每个控件给出一个状态，且必须有机器证据 + 截图：

| 状态 | 含义 | 证据要求 |
| --- | --- | --- |
| `works` | 真实点击产生了该控件承诺的结果 | `delivered=true` + 效果截图（面板/对话框/状态变化）+ 必要时二次点击内部项验证 |
| `disabled-with-reason` | 控件确实不可用，且 UI 给出原因（title/aria/data-disabled-reason） | `scan.json` 的 `disabled` + 原因文本 |
| `dead` | 能点、有 hover/focus，但没有任何承诺的结果 | `delivered=true` 且 `sigDelta` 无变化 + 截图 |
| `covered` | 面板/控件被别的层叠上下文盖住 | `hitsSelf=false` + `topmostChain` + 截图 |
| `clipped` | 控件被父容器裁剪/超宽不可达（换 5 档视口宽度验证） | `scan.json` rect 越界 + 截图 |
| `unknown` | 证据不足 | 说明缺什么，**不得**写成 works |

禁止：把「DOM 里出现了节点」当成「用户看得见」（W9 的原始缺陷正是如此）。

## 4. 分区与产出（写死，避免冲突）

| 代理 | 范围 | 端口 | 产出目录 |
| --- | --- | --- | --- |
| A1 | AppBar 左右两簇（brand/document/status/latency/⌘K/info/more） | 94xx | `docs/evidence/gui_waves/W9/A1_appbar/` |
| A2 | MenuBar 7 个菜单 + 每个菜单内的菜单项 | 94xx | `docs/evidence/gui_waves/W9/A2_menubar/` |
| A3 | CommandBar（4 段 stage + 14 命令 + 折叠钮，5 档视口宽度） | 94xx | `docs/evidence/gui_waves/W9/A3_commandbar/` |
| A4 | 停靠面板/视口 HUD/状态栏/对话框/命令面板 + 全屏层叠体检 | 94xx | `docs/evidence/gui_waves/W9/A4_panels/` |

每个目录必须包含：`REPORT.md`（逐控件表格 + 结论 + 证据路径）、`scan.json`、
`click.json`（如适用）、`shots/*.png`。**不要**修改 `apps/`、`crates/`、`tools/`
下任何文件；只写自己的产出目录。发现问题只记录，不自行改代码（修复由 Lead 统一做）。

## 5. 环境

- 页面：`http://127.0.0.1:7878/?theme=light&sample=plate`（浅色）与 `?theme=dark`（深色，
  至少覆盖关键控件一次）；127.0.0.1:7878 由 `target/release/aether-app.exe --serve 7878 --ui` 提供。
- 真实 3D 视口需要 WebGL：headless 用 SwiftShader（驱动已内置参数）。
- 固定视口：1440x900（另有 A3 的多宽度要求）。
- 截图判读：用 `read_image` 逐张看，不要凭 JSON 猜。

## 6. 已知基线（修复前，供对照）

`docs/evidence/gui_waves/W9/click_topbars_1440/` 是**修复前**的完整 32 控件点击记录：
所有点击 `delivered=true`，但 `09--menubar-file__effect.png` 里菜单**不可见** ——
这正是「DOM 有、用户看不见」的样本。
