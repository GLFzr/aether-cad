# A3 · CommandBar（第三行）真实点击审查报告 — W9

- 审查对象：`[data-testid="commandbar"]` 内 **19 个控件** = 4 段 stage 分段按钮 + 14 个命令按钮 + 1 个右侧折叠钮 `commandbar-toggle`
- 代理：A3（只审 CommandBar；端口 9463；headless SwiftShader Chromium + CDP 真实鼠标输入事件）
- 页面：`http://127.0.0.1:7878/?theme=light&sample=plate`（另跑 `theme=dark`）；服务端为修复后构建
- 工作目录：`docs/evidence/gui_waves/W9/A3_commandbar/`

## 0. 结论摘要

| 状态词 | 数量 | 控件 |
| --- | --- | --- |
| `works` | **11** | 4 段 stage + `commandbar-toggle` + 命令 `model.boolean` `model.pattern` `model.gear` `model.thread` `inspect.measure` `deliver.export` |
| `disabled-with-reason` | **2** | `command-inspect.interference` `command-inspect.dfm`（均有 `data-disabled-reason` + `title` + `disabled`） |
| `dead`（非静默失败，见缺陷 D1） | **6** | `command-model.hole` `command-model.shell` `command-model.fillet` `command-model.chamfer` `command-model.mirror` `command-model.surface`（能点、有 toast+红色求值失败横幅，但承诺的建模操作没有发生） |
| `covered` | **0** | — |
| `clipped` | **0** | — |
| `unknown` | **0** | — |

- 真实点击交付率：12/12 可点命令按钮 `delivered=true`；4/4 stage `delivered=true`；折叠钮 2 次（收起/展开）`delivered=true`。
- **5 档视口（1440×900 / 1280×800 / 1152×720 / 1024×700 / 960×600）下：0 clipped、0 covered、0 不可见、0 rect 越界**。`overflow-hidden` 命令条在窄宽度通过 `data-icon-only=true`（<1280 且双 dock 打开时隐藏文字标签、按钮缩到 32px）自适应，未裁掉右侧按钮。
- **修复确认**：从 CommandBar 打开的命令面板（布尔/阵列）现为顶层可交互面板，`overlayDiag[].hitsSelf=true`（dialog 与 listbox 都是），截图可见面板显示在视口之上、未被 commandbar/dock 任何 chrome 层遮住，输入框自动聚焦（`activeElement=command-palette-input`）且 Esc 可关闭；浅色/深色均成立。修复前基线（`W9/click_topbars_1440/09--menubar-file__effect.png`）面板不可见的问题**未复现**。
- 仍存在 1 个高严重度缺陷（6 个建模命令不可用）、1 个中严重度（错误后误报「连接失败」）、1 个低严重度（stage 无下游行为）。

## 1. 环境与证据口径

| 项 | 值 |
| --- | --- |
| 浏览器 | Chrome headless=new，`--use-angle=swiftshader`，窗口=视口，DPR=1 |
| 交互 | 仅 `tools/ui_audit/cdp.mjs`；`Input.dispatchMouseEvent`（mouseMoved→mousePressed→mouseReleased），未使用 `el.click()` |
| 抽取工具 | `scan`（19 控件枚举 + 5 点命中测试 + 逐控件 4x 裁剪图）、`click --each-reload`（逐控件前后 DOM delta + overlay 堆叠诊断）、`seq`（脚本化：click/wait/shot/eval/overlay/key，`awaitPromise` 轮询） |
| 基线保证 | 第二轮 seq 每步先 `load_poll` 轮询直到时间线 `5/5 步` 且后端 `LIVE` 才点击（第一轮 seq 因内核排队拥塞出现「同步中」基线不可用，已废弃其中状态结论，只保留 toast 文本证据） |
| 深色 | `?theme=dark&sample=plate`，4 个命令按钮 + stage + 折叠钮各验证一次 |
| 服务器 | `aether-app.exe --serve 7878 --ui`（未重启、未杀进程）；期间 `/api/health` 曾瞬时 6.8s，属内核排队，非离线 |

## 2. 控件清单与真实点击结果

> 证据列省略公共前缀 `docs/evidence/gui_waves/W9/A3_commandbar/`。`delivered` 来自 `click_light_1440/click.json`（命令按钮）或对应 `seq_*/sequence.json`。

### 2.1 stage 分段按钮（4）

| 控件 | 真实点击 | 实际结果 | 状态词 | 证据 |
| --- | --- | --- | --- | --- |
| 「建模」（radio → stage=model） | delivered=true，hitSelf=true | `commandbar[data-stage]` 与 `app-shell[data-stage]` 均回 `model`；分段高亮在「建模」 | `works`（见 D3 注） | `seq_r2_stages/sequence.json`（state_model）、`shots/03--stage_00_model.png` |
| 「装配」（stage=assemble） | delivered=true | 两个 `data-stage` 均 `assemble`，高亮切换；截图可见 | `works` | `seq_r2_stages/sequence.json`、`shots/06--stage_01_assemble.png` |
| 「检查」（stage=inspect） | delivered=true | 两个 `data-stage` 均 `inspect`，高亮切换 | `works` | `shots/09--stage_02_inspect.png` |
| 「交付」（stage=deliver） | delivered=true | 两个 `data-stage` 均 `deliver`，高亮切换 | `works` | `shots/12--stage_03_deliver.png` |
| 键盘 roving（→ 键） | ArrowRight 后 stage=assemble | 方向键移动并选中下一段（a11y 正常） | 附证 | `shots/19--stage_05_after_arrow.png` |

**D3 注**：stage 切换只改变 `data-stage` 属性和分段高亮；**视口/面板内容不随 stage 改变**（`bodyTextLen` 恒 1622、视口与左右 dock 截图前后一致）。详见缺陷 D3。

### 2.2 折叠钮（1）

| 控件 | 真实点击 | 实际结果 | 状态词 | 证据 |
| --- | --- | --- | --- | --- |
| `commandbar-toggle`（收起命令区） | delivered=true，hitSelf=true | 第 1 击：`data-collapsed=true`、`data-icon-only=true`、bar 高度 **44px → 26px**（只剩 4 stage + 14 图标按钮 + 展开箭头）；第 2 击：恢复 `false`/44px；折叠态下点 `command-model.boolean` 仍能打开命令面板（query=`bool`） | `works` | `seq_r2_toggle/sequence.json` + `shots/03--toggle_00_expanded.png`、`06--toggle_01_collapsed.png`、`09--toggle_02_expanded_again.png`、`13--toggle_03_collapsed_command_click.png` |

### 2.3 命令按钮（14）

| # | 控件（标签/快捷键） | 真实点击 | 实际结果（用户可见） | 状态词 | 证据 |
| --- | --- | --- | --- | --- | --- |
| 1 | `command-model.boolean` 布尔 B | delivered=true | 打开**命令面板**，预填查询 `bool`，列表：布尔…（并/减/交）、交集/差集/并集、长方体…；面板 `hitsSelf=true`、Esc 关闭后模型保持 5/5 步 | `works` | `seq_r2_model_boolean/sequence.json`；`click_light_1440/shots/01--command-model.boolean__overlay.png`；深色 `seq_r2_dark_model_boolean/shots/09--settled_full.png` |
| 2 | `command-model.hole` 打孔 H | delivered=true | toast「已插入 DSL 片段 / 已插入 drill_hole_1（drill_hole），正在求值…」→ 随后 **HTTP 422 求值失败**：左侧红色「未建成（求值失败）… Unsupported AetherScript pipeline operation 'plate'」，AppBar/状态栏变「连接失败」；模型仍 5/5 步、无新特征 | `dead`（非静默，D1/D2） | `seq_r2_model_hole/sequence.json`（editorError 全文）、`shots/09--settled_full.png`；toast 截图 `seq_toast_model_hole/shots/04--toast_crop.png`、`05--full_after_toast.png` |
| 3 | `command-model.shell` 抽壳 ⇧S | delivered=true | 同上错误（插入 `let shell_1 = plate \|> shell(...)` → 422 pipeline op 'plate'）；模型保持 5/5 步 | `dead`（非静默，D1/D2） | `seq_r2_model_shell/sequence.json` + `shots/09--settled_full.png` |
| 4 | `command-model.fillet` 圆角 R | delivered=true | 同上错误（`let fillet_1 = plate \|> fillet(...)`） | `dead`（非静默，D1/D2） | `seq_r2_model_fillet/sequence.json` + `shots/09--settled_full.png` |
| 5 | `command-model.chamfer` 倒角 C | delivered=true | 同上错误（`let chamfer_1 = plate \|> chamfer(...)`） | `dead`（非静默，D1/D2） | `seq_r2_model_chamfer/sequence.json` + `shots/09--settled_full.png` |
| 6 | `command-model.pattern` 阵列 P | delivered=true | 打开**命令面板**，预填查询 `pattern`，列表：阵列…（线性/圆周）、线性阵列、圆周阵列；Esc 关闭 | `works` | `seq_r2_model_pattern/sequence.json` + `shots/09--settled_full.png` |
| 7 | `command-model.mirror` 镜像 M | delivered=true | 同上错误（`let mirror_1 = plate \|> mirror(...)`） | `dead`（非静默，D1/D2） | `seq_r2_model_mirror/sequence.json` + `shots/09--settled_full.png` |
| 8 | `command-model.surface` 曲面 N | delivered=true | 插入 `nurbs_patch_1` 后 **422**：`a degree-2 patch needs at least 3 control points, got 2`（默认参数非法）；模型保持 5/5 步 | `dead`（非静默，D1/D2） | `seq_r2_model_surface/sequence.json` + `shots/09--settled_full.png` |
| 9 | `command-model.gear` 齿轮 ⇧G | delivered=true | toast「已插入 gear_1（gear），正在求值…」→ 成功：时间线 **5/5→5/7 步**，特征树新增 `gear` L6（+12.26 cm³ 正常）与 `__workspace` 步；模型仍在 | `works` | `seq_r2_model_gear/sequence.json`、`shots/09--settled_full.png`；toast `seq_toast_model_gear/shots/04--toast_crop.png` |
| 10 | `command-model.thread` 螺纹 ⇧T | delivered=true | toast「已插入 thread_1（thread），正在求值… · 螺纹是真螺旋牙；体积口径 not_covered」→ 成功：时间线 **5/7 步** | `works` | `seq_r2_model_thread/sequence.json`、`shots/09--settled_full.png`；toast `seq_toast2_model_thread/shots/04--toast_crop.png`、`05--full_after_toast.png` |
| 11 | `command-inspect.measure` 测量 ⇧M | delivered=true | 视口工具激活：`[data-tool]` **select → measure**，视口 HUD 提示「测量: 点选 2 点=距离，第 3 点=角度（第 2 点为顶点）；Esc 结束」，按钮呈激活态；模型不动 | `works` | `seq_r2_inspect_measure/sequence.json`、`shots/09--settled_full.png` |
| 12 | `command-inspect.interference` 干涉检查 I | 点击命中=false（disabled，`pointer-events:none`），中心落点为其父容器；点击后无 toast、无面板、无状态变化 | 不可用且给出原因：`data-disabled-reason=干涉检查为 library-only（05 §4.5），产品通道未接线`，`title` 同文 | `disabled-with-reason` | `scan_w1440/scan.json`（disabled/reason/title）、`seq_r2_inspect_interference/sequence.json`（no effect） |
| 13 | `command-inspect.dfm` DFM 检查 D | 同上（disabled 点击穿透） | 原因：`MCP 网关 G6（/api/mcp 29 工具）接线后可用`（`data-disabled-reason`+`title`） | `disabled-with-reason` | `scan_w1440/scan.json`、`seq_r2_inspect_dfm/sequence.json` |
| 14 | `command-deliver.export` 导出 E | delivered=true | toast「导出完成 / AetherPart_stp.stp · 34562 字节」（绿色成功），并产生真实下载；`downloads/AetherPart_stp.stp` 34562 B 与 toast 一致 | `works` | `seq_r2_deliver_export/sequence.json`、`seq_toast2_deliver_export/shots/04--toast_crop.png`、`downloads/AetherPart_stp.stp` |

补充（全部 12 个可点命令按钮）：`click_light_1440/click.json` 中 `delivered=true` 12/12、`blocked=0`；其中布尔/阵列的 `overlayDiag` 明确 `hitsSelf=true`，其余为 toast/工具/求值路径（无 role=menu/dialog 覆盖问题）。

### 2.4 深色主题覆盖（命令按钮点击）

| 控件 | 结果 | 状态词 | 证据 |
| --- | --- | --- | --- |
| `command-model.boolean`（dark） | 面板打开、query=`bool`、`hitsSelf=true`、Esc 关闭 | `works` | `seq_r2_dark_model_boolean/sequence.json`、`shots/09--settled_full.png` |
| `command-model.hole`（dark） | 同浅色失败路径（toast + 红色求值失败横幅 + 「连接失败」） | `dead`（D1/D2） | `seq_r2_dark_model_hole/sequence.json`、`shots/09--settled_full.png` |
| `command-inspect.measure`（dark） | `data-tool=measure`，HUD 测量提示可见 | `works` | `seq_r2_dark_inspect_measure/sequence.json` |
| `command-deliver.export`（dark） | toast「导出完成 … 34562 字节」，真实下载 | `works` | `seq_r2_dark_deliver_export/sequence.json` |
| stage「检查」+ 折叠钮（dark） | stage→inspect；折叠 44→26px，展开恢复 | `works` | `seq_r2_dark_stages_toggle/sequence.json`、`shots/03--dark_00_model.png`、`06--dark_01_inspect.png`、`09--dark_02_collapsed.png` |

## 3. 5 档视口宽度可达性矩阵

### 3.1 每档宽度总体判定

| 视口 | `data-icon-only` | 命令条 root | 命令区可用宽（scroller） | 4 段 stage 右边界 | 14 命令最大右边界 | 折叠钮右边界 | 越界(>width) | 被命令区裁切 | 可点控件命中失败 | `covered` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1440×900 | false（带文字标签） | 0,52,1440×44 | [152, 1410] | 141 | 956 | 1436 | 0 | 0 | 0 | 0 |
| 1280×800 | false（带文字标签） | 0,52,1280×44 | [152, 1250] | 141 | 956 | 1276 | 0 | 0 | 0 | 0 |
| 1152×720 | **true（纯图标）** | 0,52,1152×44 | [152, 1122] | 141 | 626 | 1148 | 0 | 0 | 0 | 0 |
| 1024×700 | true | 0,52,1024×44 | [152, 994] | 141 | 626 | 1020 | 0 | 0 | 0 | 0 |
| 960×600 | true | 0,52,960×44 | [152, 930] | 141 | 626 | 956 | 0 | 0 | 0 | 0 |

- 判据：`rect.x+rect.w <= width` 全部成立；每个控件中心 `elementFromPoint` 命中自身（`hitContainsSelf=true`）；按钮右边界均 ≤ 命令区 scroller 右边界（`overflow-hidden` 未发生裁切）。
- 窄宽度自适应机制：`shouldUseIconOnlyCommands(width<1280 && 双 dock 展开)` → 隐藏文字标签（按钮 52px→32px），14 个按钮总右边界从 956 缩到 626，因此在 960 宽仍有 304px 余量；图标按钮保留 `title`（如「布尔 · B」）与 `aria-label`，无信息丢失。

### 3.2 19 控件 × 5 档命中矩阵（`scan.json`）

```
控件                              1440  1280  1152  1024  960
stage 建模/装配/检查/交付 (×4)     H     H     H     H     H
command-model.boolean             H     H     H     H     H
command-model.hole                H     H     H     H     H
command-model.shell               H     H     H     H     H
command-model.fillet              H     H     H     H     H
command-model.chamfer             H     H     H     H     H
command-model.pattern             H     H     H     H     H
command-model.mirror              H     H     H     H     H
command-model.surface             H     H     H     H     H
command-model.gear                H     H     H     H     H
command-model.thread              H     H     H     H     H
command-inspect.measure           H     H     H     H     H
command-inspect.interference      hD    hD    hD    hD    hD
command-inspect.dfm               hD    hD    hD    hD    hD
command-deliver.export            H     H     H     H     H
commandbar-toggle                 H     H     H     H     H
```

- `H`=hitContainsSelf=true；`hD`=disabled（`pointer-events:none`，中心命中其父 flex div，`occluderChain` 为该 div → `commandbar` → `app-shell`，是**祖先穿透**而非被别的层叠上下文盖住，不构成 `covered`）。
- 每档 `counts`：`controls=19, invisible=0, fullyCovered=2（仅上述 2 个 disabled 的穿透）, partiallyCovered=0`。
- 逐档全页截图：`scan_w1440/full--light.png` … `scan_w960/full--light.png`（960 宽可见 14 个纯图标按钮 + 折叠箭头，均未被右侧裁掉）。

## 4. 剩余缺陷清单

### D1（高）6 个建模命令点了必失败：插入的 DSL 用「上游变量名」当管线算子，内核 422

- 现象：真实点击 `打孔/抽壳/圆角/倒角/镜像/曲面` 后，先出现绿色 toast「已插入 DSL 片段 …正在求值…」，约 0.5–1.5s 后左侧特征树出现红色「**未建成（求值失败）**」，内容为
  `AETHER kernel /api/evaluate failed with HTTP 422: {"error":"Evaluation failed: Unsupported AetherScript pipeline operation 'plate'",…,"stale_state_cleared":true}`；曲面命令为 `a degree-2 patch needs at least 3 control points, got 2`。
- 触发条件：`?sample=plate` 载入 5/5 步样件后，直接点命令条上的这 6 个按钮（浅色、深色、1440 视口下 100% 复现）。
- 机理线索（只取证未改码）：命令层把插入语句拼成 `let drill_hole_1 = plate |> drill_hole(...)`（`seq_r2_model_hole/shots/12--settled_leftdock_crop.png` 与 `sequence.json.sourceTail` 可见全文），内核把管线源 `plate` 当作算子名解析 → 422。`gear/thread` 是独立算子（无上游）所以成功；`surface` 是默认参数本身非法。
- 用户影响：**14 个高频命令里 6 个不可用**；好在模型未被清空（5/5 步保持），错误横幅提供“重试求值/回退”，属“非静默失败”。
- 证据：`seq_r2_model_hole/sequence.json`（`editorError` 全文）、`seq_r2_model_hole/shots/09--settled_full.png`、`12--settled_leftdock_crop.png`；`seq_r2_model_surface/sequence.json`；`seq_r2_dark_model_hole/shots/09--settled_full.png`。
- 建议：属 G2 command/DSL planner（`insertOperatorStatement` 的上游引用形式）与内核管线解析问题，需 Lead 转派；不在 CommandBar 层叠范围内。

### D2（中）一次求值 422 后 AppBar/状态栏误报「连接失败」

- 现象：D1 中的 422 是**请求级求值错误**，但错误回来后顶部 AppBar 后端胶囊与底部状态栏都变红色「**连接失败**」，同时 `/api/health` 仍 200、页面刷新即恢复 LIVE。命令条本身工作正常，但用户会误以为断网/内核掉线。
- 复现：载入 sample 后点「打孔」，1–2s 内观察顶部/底部状态（见截图右上角与左下角）。
- 证据：`seq_toast_model_hole/shots/05--full_after_toast.png`（红「连接失败」+ 红色未建成横幅同屏）、`seq_r2_model_hole/sequence.json` 的 `statusBackend="连接失败"`。
- 建议：状态层把“请求失败（422）”与“连接失败（网络/健康检查）”分开。

### D3（低）stage 分段只改状态属性与高亮，不改变视口/面板

- 现象：4 个 stage 点击均正确更新 `commandbar[data-stage]` 与 `app-shell[data-stage]`，也正确移动分段高亮；但视口、左右 dock、时间线内容完全不变（`bodyTextLen` 恒 1622，前后截图逐像素观感一致）。
- 影响：若设计预期“阶段驱动面板/视口上下文”，则该 promise 目前只完成状态位；若仅作为命令可用性/上下文占位，则属正常，但用户看不到“切换后发生了什么”。
- 证据：`seq_r2_stages/sequence.json`（4 次 state 的 bodyLen 均 1622）、`shots/03,06,09,12`。
- 建议：Lead 确认产品口径；如属未实现，建议后续 wave 补面板/视口上下文（或至少在状态栏提示当前阶段）。

### O1（旁证，不属 CommandBar 范围）

`960×600` 恰好不触发 dock 自动折叠（阈值是严格 `< 960`），左右 dock 保持 280+320，中央视口被压到 < `min-w-[480px]` 并被 workspace `overflow-hidden` 裁切（`scan_w960/full--light.png` 可见视口被两侧 dock 夹窄）。CommandBar 自身在该宽度完全可达，此条供 A4/Lead 复核 shell 布局。

## 5. 修复确认（层叠/遮挡回归）

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 命令条→命令面板（布尔） | `role=dialog` 面板 `overlayDiag.hitsSelf=true`，`role=listbox` 同样 true；面板矩形 (400,90,640,207) 处在视口上方且为顶层，输入框自动聚焦，Esc 可关闭 | `click_light_1440/click.json`（command-model.boolean）、`click_light_1440/shots/01--command-model.boolean__overlay.png` |
| 命令条→命令面板（阵列） | 同上，hitsSelf=true，query=`pattern` | `click_light_1440/click.json`、`seq_r2_model_pattern/sequence.json` |
| CommandBar 自身 19 控件 | 5 档宽度全部 `hitContainsSelf=true`（disabled 2 个为 pointer-events 穿透，见 3.2 注）→ **无 covered** | `scan_w*/scan.json`、`probes/avail_w*.json` |
| 窄宽度裁切 | 5 档宽度 **无 clipped**；窄宽度自动 icon-only，最右按钮 626 ≪ 960 | `scan_w*/scan.json`、`probes/avail_w*.json`、`scan_w960/full--light.png` |
| 深色主题 | 面板/横幅/激活态在深色下同样可见、顶层可交互 | `seq_r2_dark_model_boolean/shots/09--settled_full.png`、`seq_r2_dark_model_hole/shots/09--settled_full.png` |

## 6. 未验证 / 限制

1. **未使用 OS 级真实指针**（`--real-pointer` / SendInput）：按协议允许，使用 CDP `Input.dispatchMouseEvent` 的完整 mouseMoved→mousePressed→mouseReleased 序列；未覆盖“真实窗口被其他窗口遮挡”场景。
2. 仅 headless 验证（按任务禁止开可见窗口）；未验证 100%/125%/150% 系统 DPI、未验证窗口缩放/滚动时面板跟随（非 CommandBar 范围）。
3. 键盘可达性只验证了 stage 的 ArrowRight roving；未逐一验证 Tab 焦点顺序与每个按钮的聚焦环截图。
4. 未验证 hover 视觉态截图（点击序列中已发送 mouseMoved，但未逐控件截图对比）。
5. D1/D2 的根因在 G2 命令层/内核（非 CommandBar chrome），本报告只做现象与界面取证，未改任何源码。
6. 期间内核排队导致第一轮部分 `seq_cmd_*` 基线（`sample=plate` 未在 1.5s 内完成求值）出现「同步中/0 步」；报告结论一律取第二轮带 `load_poll`（等到 5/5 步）的 `seq_r2_*` / `seq_toast2_*` 数据；第一轮只保留 toast 文本作旁证。
7. `deliver.export` 是真实下载：在系统 `Downloads` 生成了 `AetherPart_stp.stp`（34562 B）与 `AetherPart_stp (1).stp`，已复制到 `downloads/` 作为证据；未清理系统下载目录。
8. stage 的“无下游行为”是否算缺陷取决于产品口径，已按低严重度记录（D3）。

## 7. 证据索引（相对 `docs/evidence/gui_waves/W9/A3_commandbar/`）

| 目录/文件 | 内容 |
| --- | --- |
| `scan_w1440/` … `scan_w960/` | 5 档宽度 `scan.json`（19 控件枚举/命中/rect/disabled/reason）+ `full--light.png` + 每控件 4x 裁剪图 |
| `probes/avail_w*.json` | 5 档宽度详细探针：stage/命令/折叠钮 rect、`inViewport`、clip 祖先、`data-disabled-reason`、scroller 边界、theme |
| `probes/probe_commandbar.js`、`probe_load_timeline.js`、`summarize_scan.mjs`、`gen_plans*.mjs`、`gen_toast_plans.mjs` | 复现用脚本（只读页面，不写仓库其他文件） |
| `click_light_1440/click.json` + `shots/` | 12 个可点命令按钮逐控件真实点击：delivered / DOM sigDelta / overlayDiag / before-after-effect 截图 |
| `seq_r2_stages/`、`seq_r2_toggle/`、`seq_r2_dark_stages_toggle/` | stage 切换、折叠钮、深色 stage+toggle 的 sequence.json + 截图 |
| `seq_r2_<command>/`（14 个） | 每命令：加载轮询、点击前基线、点击后即时 toast、6s 后 settled 状态（error banner/tree failure/step count/source 全文）、全页截图 |
| `seq_toast_model_hole/`、`seq_toast_model_gear/`、`seq_toast2_model_thread/`、`seq_toast2_deliver_export/` | toast 可见性特写（`hitsSelf` 级证据） |
| `seq_r2_dark_<command>/`（4 个） | 深色命令点击 |
| `downloads/AetherPart_stp.stp`、`AetherPart_stp_1.stp` | 导出命令真实下载的 STP（34562 B，与 toast 字节数一致） |
| `plans/` | 全部 21+ 个 seq 计划 JSON（可重放） |
