# W9 · A4 停靠面板 / 视口 HUD / 状态栏 / 对话框 / 全站层叠 审查报告

- 代理：A4（`a4-panels`） · 端口 9464（headless Chromium + SwiftShader，唯一交互工具 `tools/ui_audit/cdp.mjs`）
- 页面：`http://127.0.0.1:7878/?theme=light&sample=plate`（深色 `?theme=dark` 抽检）
- 视口：1440×900，DPR 1
- **证据对应构建**：`apps/workbench-ui/dist/assets/index-C3juEmQr.js`（构建时间 03:05；源码 `overlayLayer.tsx` 于 03:29 又有改动，仅影响菜单焦点，不影响本报告中所有层叠结论）
- 判据：`scan.json.hitContainsSelf` / `click.delivered` / `seq` 的 `eval` 实测值 + `overlayDiag[].hitsSelf`；**每张截图均用 `read_image` 读图**；WebGL 画面一律用全页截图判读（见 §8 证据限制 R1）

---

## 0. 结论摘要（缺陷置顶）

| # | 严重度 | 缺陷 | 状态词 | 证据 |
|---|---|---|---|---|
| D1 | **P1** | **视口底部工具条被命令行输入框整体覆盖**：选择/测量/剖切/适配/网格/投影/显示样式(4)/选择过滤(3) 共 **17 个交互控件** 的中心与 5 点采样全部命中 `line-editor-input`；真实点击「测量」只会把焦点送进命令行，工具不激活 | `covered` | `scan_viewport/scan.json`、`scan_shell/scan.json`、`seq_viewport/sequence.json` step 4/6/7、`crops/01-vp-toolbar-vs-lineeditor.png`、`crops/02-vp-toolbar-right-half.png` |
| D2 | **P1** | **视口右键菜单未 portal**：`z-20 absolute` 在 `viewport3d{overflow:hidden}` 内，被视口底边裁剪、并被命令行（同为 z-20、DOM 更晚）覆盖。(600,400) 打开时底部 ~25px 不可达；(330,640) 打开时 **413px 高面板仅 ~148px 在视口内，其余 265px 不可达** | `clipped` + `covered` | `seq_status_ctx/sequence.json` step 11/19、`seq_focus_clip/sequence.json` step 23、`crops/03-context-menu-bottomleft.png`、`crops/04-context-menu-center.png` |
| D3 | P2 | **菜单打开后焦点不进入面板 → Esc/方向键失效**（鼠标或键盘打开都一样；程序化把焦点放进菜单后 ArrowDown/Esc 正常）。根因：**运行中的 bundle 里预测量样式仍是 `visibility:hidden`**（dist 内含该串），隐藏元素无法聚焦；源码已改 `opacity:0`（注释 W9 A1 P2-1）但**未进当前构建** | `dead`（键盘路径） | `seq_menu_focus/sequence.json`、`seq_menu_probe/sequence.json`、`seq_menu_probe2/sequence.json`、`apps/workbench-ui/dist/assets/index-C3juEmQr.js` |
| D4 | P2 | **左右 dock 头部「过滤 / 刷新」按钮永久 disabled，`title` 只有控件名、没有原因**（×4） | `disabled-without-reason` | `seq_leftdock2/sequence.json` step 2、`scan_left`/`scan_right` |
| D5 | P3 | 树「求值失败」节点在点击「回滚到最近好步」后仍保留（`lastError` 未清，需下一次成功求值才消失） | 诚实性小瑕 | `seq_leftdock2/sequence.json` step 51-52、`crops/11-tree-failure-node.png` |
| D6 | P3 | ViewCube 的 后/左/底 面 `role=button` 但几何上被可见面遮挡（`hitsSelf=false`，3D 语义正常，建议 aria 隐藏不可见面） | 建议项 | `scan_viewport/scan.json`、`scan_shell/scan.json` |

> 未发现「看起来能点、点了没反应」的 `dead` 普通控件（D3 仅键盘路径）；除 D1 外，全站非浮层交互控件点检全部命中自身。

---

## 1. 状态词统计

| 状态 | 数量 | 说明 |
|---|---|---|
| works | 48 | 详见分区表格（含二次点击/状态变化验证） |
| disabled-with-reason | 12 | 树编辑 4（“该编辑需要写回 DSL 并重新求值，当前版本尚未开放”）、回滚预览 1（“已在最后一步…”）、时间线导出 1（按步导出暂无真实通道，正文 120+ 字原因）、设计表/重置 2、时间线「下一步」末端 1、`params-*` 3（无参数时的诚实空态不计） |
| disabled-without-reason | 4 | 左右 dock 头部过滤/刷新（D4） |
| covered | 17 | 视口底部工具条（D1） |
| clipped | 2 | 右键菜单（D2：视口裁剪 + 命令行覆盖） |
| dead | 1 | 菜单键盘路径（D3，仅键盘） |
| unknown | 5 | 画布点选面、框选、测量落点、导入文件选择、原生 title tooltip 可视（见 §7） |

扫描规模：`scan_shell` 215 控件（202 可见，46 “未命中自身”＝14 disabled + 32 非交互 HUD 叠层/被遮工具条）；`scan_dark` 157 控件，层叠结论与浅色一致。

---

## 2. 区域表格 · 左停靠区（`left-dock`，标题「设计历史」+ Tab：特征树/代码）

> 注意：任务书写的「设计历史/特征树/代码 三个 Tab」与实现不符——「设计历史」是面板标题，**面板内只有 2 个 Tab**（`#slot-left-tab-feature-tree` / `#slot-left-tab-code-editor`，DOM id 而非 data-testid）。

| 控件 | 真实点击 | 实际结果 | 状态词 | 证据 |
|---|---|---|---|---|
| Tab「代码」 | 是 | 代码面板出现，`editor-textarea` 402 字符源码；Tab 回到特征树正常 | works | `seq_leftdock2` step 3-9、`crops/11` 同目录 shots |
| Tab「特征树」 | 是 | 5 行步骤树 + 基准/原点 4 节点 | works | 同上 |
| 树过滤输入 `tree-filter` | 是（输入） | “drill”→4 行；“zzz”→0 行 + `tree-filter-empty`「没有匹配的特征／清除过滤」诚实空态；清空恢复 5 行 | works | `seq_leftdock2` step 10-26、`seq_shortcut_leak` step 12-16 |
| 过滤清除按钮 `tree-filter-clear` | 是 | 过滤清空、行恢复 | works | `seq_shortcut_leak` step 15-16 |
| 树行点击（L1） | 是 | 视口回滚到步骤 1、`timeline-count`=1/5、`status-steps`=1/5、`rollback-readout`=1/5、其后 4 行置 `data-after-rollback`、右dock质量属性改显「步骤 1/5 · plate 快照」 | works | `seq_leftdock2` step 27-29、`shots/29--53-row-L1-full.png` |
| 树行点击（L5） | 是 | 恢复到 5/5，视口还原 | works | 同上 step 30-31 |
| 基准组展开/折叠 `tree-base-toggle` | 是 | aria-expanded 切换，4 节点显隐 | works | 同上 step 27-34 |
| 展开全部 / 折叠全部 | 是 | 4 节点 / 0 节点 | works | 同上 |
| 回滚刻度 `rollback-tick`（第2步） | 是 | 读数 2/5、活动行 L2、视口对应快照 | works | 同上 step 32-33 |
| 上一/下一回滚位置 | 是 | 2/5→3/5→2/5；末步时「下一步」disabled（无原因文本，属可接受） | works | 同上 step 37-40 |
| 回滚预览 `rollback-preview` | 是 | 现文档为单条 `plate = box(...) \|> drill_hole(...)…` 多算子管道 → **诚实拒绝**：“预览失败（已保留原快照）：该步与后续步骤共享同一条语句…暂不支持逐步预览截断”；内核 `/api/snapshot/4/binary` 仍 200（未污染内核） | works（诚实拒绝） | 同上 step 34-37、`crops` 目录外的 `shots/36--54-preview-banner.png` |
| 树编辑动作 ×4 | 否（disabled） | `title` 给出真实原因“该编辑需要写回 DSL 并重新求值，当前版本尚未开放” | disabled-with-reason | `scan_left/scan.json` |
| dock 头部 过滤/刷新 | 否（disabled） | `title`=“过滤”/“刷新”（只有名字） | disabled-without-reason | D4 |
| dock 收起/展开 | 是 | 280px ↔ 28px 轨；`left-dock-expand` 出现并可恢复 | works | `seq_leftdock2` step 53-57 |
| 代码编辑器重算（Ctrl+Enter） | 是 | 有效源码→无错误；故意加 `let bad = `→真实内核 **HTTP 422** 错误 banner（含行列与修复建议）、树出现「未建成（求值失败）」失败节点 + 重试/回滚 | works | `seq_leftdock2` step 42-52、`crops/11-tree-failure-node.png` |
| 失败节点 重试/回滚 | 是 | 重试再次诚实 422；回滚把活动步设为 L5（失败节点仍在，D5） | works（含 D5） | 同上 |
| 树行上 Backspace | 是（键盘） | 触发 `edit.deleteFeature` → toast「命令尚未接线「删除选中特征」…」；在文本输入框内 Backspace **不会**触发（快捷键有文本输入守卫） | works（诚实 pending） | `seq_shortcut_leak/sequence.json` |

## 3. 区域表格 · 右停靠区（`right-dock`，属性检查器：属性/参数）

| 控件 | 真实点击 | 实际结果 | 状态词 | 证据 |
|---|---|---|---|---|
| Tab「属性」/「参数」 | 是 | 切换 tabpanel；默认样本文档无 `@param` → 参数页诚实空态「当前程序没有参数…」 | works | `seq_rightdock` step 2-12、`seq_params2` |
| 质量属性 / 惯量块（只读） | — | 随活动步更新（L1：115200 mm³/0.9043 kg；L5：112787.26 mm³/0.8854 kg）；惯量块给出「不可用（原因）…惯量未知，不是零」 | works（只读展示） | `seq_leftdock2` shots、`scan_right/scan.json` |
| `Select` 下拉（任务书重点） | 不可用 | **生产 UI 中不存在 Select/listbox**：`Select` 原语仅出现在测试；右 dock 只有 NumberInput+Slider；全站唯一 `role=listbox` 是命令面板列表 | —（未出现） | `scan_right`（0 个 listbox/select）、源码 `features/params/*`；命令面板 listbox 见 §6 |
| 参数输入框（用 `@param` 程序验证） | 是（输入+Enter） | 超范围 `999`→行内错误「超出参数契约范围 10.00 mm – 100.00 mm，未提交」，输入回落 100.00，**不提交**；合法 `60`→提交成功：源码字面量改写为 `param width = 60.000mm`，内核重算（part 体积 6.4→9.6 cm³、聚合 119.19→122.39），pending 指示出现后消失 | works | `seq_params2` step 16-31、`seq_commit/sequence.json`、`crops/10-param-out-of-range.png` |
| 参数组折叠 `Body`（disclosure） | 是 | aria-expanded 切换、4 行↔0 行 | works | `seq_params2` step 55-58 |
| 参数搜索 | 是（输入） | 「wid」→仅 width 行；清空恢复；summary「2 项 · 1 组 · 0 只读」 | works | `seq_params2` step 47-54、`crops/08-params-panel.png` |
| 设计表 / 重置 | 否（disabled） | `title` 给出真实原因（“设计表：G6 设计表接线后可用”“重置：源码初值不可得（会误改源码），暂不可用”） | disabled-with-reason | `seq_params2` step 11 |
| 滑杆范围 ⓘ Tooltip | 是（hover） | `role=tooltip` 出现且可见（240×17 @1274,321），文案「滑杆范围（非规格边界）…」；未 portal（z-tooltip=70 在 dock 层叠上下文内），本位置未遮挡 | works | `seq_params2` step 14、`crops/09-slider-tooltip.png` |
| dock 收起/展开 | 是 | 320px ↔ 28px | works | `seq_rightdock` step 24-28 |
| dock 头部 过滤/刷新 | 否（disabled） | 无原因 | disabled-without-reason | D4 |

## 4. 区域表格 · 底部时间线（`timeline-drawer`，88px / 200px / 22px）

| 控件 | 真实点击 | 实际结果 | 状态词 | 证据 |
|---|---|---|---|---|
| 步骤 chip ×5 | 是 | 点第3片：活动片 index=2、`第 3 / 5 步`、状态栏 3/5、视口 HUD `步 3/5`、视口切到第3步快照 | works | `seq_timeline` step 3-4、`crops/16-timeline-controls.png` |
| 上一步 / 下一步 | 是 | 3/5→4/5→3/5；末步时「下一步」disabled | works | 同上 step 6-9 |
| 速度 0.5×/1×/1.5×/2× | 是 | 单选组 aria-checked 正确切换（1.5× 选中） | works | 同上 step 10-11 |
| 播放 / 暂停 | 是 | aria-label 播放↔暂停、进度 0.78/0.92、活动片随动画推进；title 明说“这是基于已返回快照的 UI 动画，不是后端 4D 播放” | works | 同上 step 13-16 |
| 进度滑杆 | 是 | 点击中部→value 0.5 / aria 50% | works | 同上 step 18-19 |
| 导出（按步） | 否（disabled） | 不产生文件/不弹 toast；`title` 与 `sr-only` 说明完整原因（120+ 字） | disabled-with-reason | 同上 step 20-21、`crops/16` 区域截图 |
| 放大 / 收起 / 展开 | 是 | 88→200→88；收起为 22px 轨并出现 `timeline-expand`，展开回 88 | works | 同上 step 23-32、`shots/25,30` |

## 5. 区域表格 · 视口（HUD / ViewCube / 命令行 / 右键菜单 / 画布）

| 控件 | 真实点击 | 实际结果 | 状态词 | 证据 |
|---|---|---|---|---|
| 「等轴测 · 透视」视图标签按钮 | 是 | 投影切换：标签变「等轴测 · 正交」，全页截图可见透视→正交变化 | works | `seq_viewcube` step 3-6、`shots/06` |
| ViewCube 可见面/角 | 是 | 点「前」面→`前视 · 正交`+截图视角变化；点角→`等轴测`；背/左/底面几何遮挡不可点（3D 语义） | works（含 D6 建议） | `seq_viewcube` step 7-21、`seq_projection` step 10-23 |
| **视口底部工具条**（选择/测量/剖切/适配/网格/投影切换/显示样式×4/选择过滤×3） | 是（真实 CDP 点击） | **全部命中 `line-editor-input`**：点「测量」→ `activeElement = line-editor-input`，按钮 `aria-pressed` 仍 false → 工具未激活；`scan` 5 点采样 0/5 命中 | **covered** | D1；`seq_viewport` step 2-8、`crops/01`、`crops/02` |
| 命令输入框 `line-editor` | 是（点击/输入） | 可聚焦可输入；自身未被遮挡（它正是覆盖者） | works（作为覆盖源） | 同上 |
| 视口右键菜单 | 合成 `contextmenu` 事件打开（工具无右键 op） → 菜单项为真实点击 | 菜单渲染完整 15 项（视图/显示样式/剖切/投影/清除选择）；点「前视」后菜单关闭且视角变为 `前视 · 透视`；Esc 关闭；**但靠视口下半部打开时被裁剪** | `clipped`+`covered`（D2）；交互本身 works | `seq_status_ctx` step 9-22、`crops/03`、`crops/04` |
| 画布点选面/边 | 是（2 个板面内坐标：620,430 / 760,480） | `status-selection` 恒为 `0面 —边`、`viewport-selection` `0 面 · 0 边`，属性面板仍空态 | **unknown**（2 次均无选中；未能区分坐标/拾取时机/mesh 未就绪） | `seq_rightdock` step 15-22 |
| 框选（Alt+拖拽）/ 面板拖拽 resize | 不可 | 允许工具 `seq` 无 drag op | unknown | — |
| 视口 HUD 提示/警告/统计/坐标轴 | — | `pointer-events:none` 非交互（命中 canvas 属预期），无死控件 | 非控件 | `scan_viewport/scan.json` |

## 6. 区域表格 · 状态栏 + 对话框/命令面板

**状态栏（`statusbar`，10 控件，`scan_status` 0 blocked）**：全部 `title` 存在（延迟/步数/单位/坐标/面边/水密/警告/消息），后端字段由 `status-pill` 提供 aria/title 说明；点击字段不产生动作、无 toast、无 focus（`BODY`）——状态栏本身不承诺可点，判 `works`（只读+原生 title）。**限制**：headless 截图不含 OS 级原生 tooltip，只能证明 title 属性存在（见 §7）。

| 控件 | 真实点击 | 实际结果 | 状态词 | 证据 |
|---|---|---|---|---|
| ⌘K 命令面板（键盘 `s` 与 `command-palette-button` 均可开） | 是 | `role=dialog aria-modal=true`、输入框自动聚焦、86 个选项、`role=listbox` 命中自身；输入「能力」精确筛出 1 项；ArrowDown 选中；Enter 执行 | works | `seq_palette` step 3-12、`crops/12-palette.png` |
| 面板焦点/关闭 | 是（Tab/Esc/背景点击） | Tab×2 焦点仍在面板内；Esc 关闭；关闭后 dock 可继续点击 | works | `seq_palette` step 14-22、`seq_dialogs2` step 11-16 |
| 能力清单对话框 | 是 | 29 个 `capability-tool`、7 条边界；展开工具显示 `capability-params` 参数表（来自 inputSchema） | works | `seq_palette` step 12、`seq_dialog_actions` step 17-19、`crops/13-capabilities-dialog.png` |
| 诊断中心 | 是 | 诚实空态「还没有诊断记录…不在本地伪造记录」+ 图例/清空按钮 | works | `seq_palette` step 27 |
| 交付中心 | 是 | 8 个导出项（STP/IGS/STL/HLR 可用，DXF/SVG disabled 带原因）；**刷新**可点；**点「导出 STP」真实产出** toast「导出完成 AetherPart.stp」 | works | `seq_dialog_actions` step 5-11、`crops/14-delivery-dialog.png` |
| 导入向导 | 是（打开/关闭） | 向导与 `import-file-input` 存在；真实文件选择会弹 OS 对话框（headless 不可选） | works（打开）/ 文件选择 unknown | `seq_palette` step 40-41、`crops` 目录 `C6` 全页 shot |
| 对话框 Esc / 背景点击关闭，关闭后页面可操作 | 是 | Esc 关闭、点背景关闭、焦点回退；随后点击右 dock 收起成功；`role=dialog/menu/listbox` 计数归 0 | works | `seq_dialogs2` step 10-26 |

---

## 7. 「同类层叠问题是否残留」专节

**结论：顶栏那一类（Popover/Menu/Select 面板被同级层叠上下文盖住）——修复有效，无残留；但「同类根因」（浮层未 portal / 同级 z-index 竞争）在视口区仍残留 2 处，均为可复现的真实遮挡/裁剪。**

### 7.1 已确认修复（无残留）

| 检查 | 结果 | 证据 |
|---|---|---|
| `#aether-overlay-root` 存在 | 是，`position:fixed; inset:0; z-index:40; pointer-events:none`，打开面板时 `children=1`、关闭后 0 | `seq_layering` step 2/4/11/20；`seq_viewport` step 2 |
| 菜单栏「文件」菜单 | rect (8,49,176,124)，`position:fixed`、`inOverlayRoot=true`、`hitsSelf=true`；**原先被 right-dock 遮住的点 (90,110)/(90,140) 现在命中菜单自身**（菜单画在左 dock 之上） | `seq_layering` step 3-5、`crops/05-file-menu-over-dock.png` |
| AppBar「更多」菜单 | rect (1256,29,176,288)，portal 内、hitsSelf=true；点「深色」→`data-theme=dark`（全页截图确认），再点「浅色」恢复 | `seq_layering` step 10-18、`crops/06`、`crops/15-dark-theme.png` |
| AppBar「信息」Popover | rect (1142,29,268,108)，`role=dialog`、portal 内、hitsSelf=true；点外部关闭 | `seq_layering` step 19-23、`crops/07-info-popover.png` |
| overlay 空层不挡页面 | 无面板时 `elementFromPoint(700,600)=canvas`；`pointer-events:none` 生效 | `seq_layering` step 6 |
| z-index 基线 | chrome 层（appbar/左右 dock/timeline/statusbar）=10，overlay-root=40（在其上），modal=50（对话框在其上） | `seq_layering` step 24 |
| 对话框/命令面板 | body portal、`z-modal=50`、`role=dialog aria-modal`、hitsSelf=true、焦点陷阱、Esc/背景关闭、关闭后无残留 | `seq_palette` step 3-4、`seq_dialogs2` |
| 深色主题 | `scan_dark` 157 控件，遮挡类别与浅色完全一致（工具条被覆盖、disabled、ViewCube 隐藏面），无深色专属新问题 | `scan_dark/scan.json` |

### 7.2 同类残留（有）

1. **D1 视口底部工具条被命令行覆盖** —— 不是 Popover，而是**同级定位元素的 z 竞争**：`line-editor-host` 是 `viewport-host` 的兄弟、`absolute bottom-1 left-1 z-20`；HUD（含 `viewport-toolbar`）是 `z-10`；两者都声明“视口左下角”。命令行后出现 → 覆盖工具条 20/26px 高，17 个控件全部不可点。与顶栏缺陷同根因（z-index 只在最近层叠上下文内有效 / 无 portal 的浮层竞争同一空间）。
2. **D2 视口右键菜单未 portal** —— 自绘 `absolute inset-0 z-20` + 面板绝对定位，被 `viewport3d{overflow:hidden}` 裁剪，并被 `line-editor-host`（z-20，DOM 更晚）覆盖。**这是本次「同类层叠」检查最重要的残留**：它没有走 `OverlayPortal`，因此既不能被视口边界翻转，也无法盖住视口外的 chrome。

### 7.3 全站非浮层控件抽检

`scan --scope '[data-testid="app-shell"]'`：215 控件 / 202 可见 / 46 未命中自身，构成 = 14 disabled（预期）+ 32 非交互 HUD 叠层与上述 17 个工具条控件 + 4 个 ViewCube 隐藏面。**除 D1/D2/D4 外没有发现「live 控件被遮挡」**；顶栏（A1/A2/A3 区域）在 1440 宽下 `hitContainsSelf` 全为 true。

---

## 8. 未验证 / 证据限制

| # | 项 | 原因 |
|---|---|---|
| R1 | `seq` 的 **clip 截图在含 WebGL 的页面上不可靠**（同一证据里两次不同状态的 clip 得到相同 sha / 视口区空白）；本报告所有视口判读改用**全页截图**（`shot` 无 clip），并以 `elementFromPoint`/`eval` 为机器判据 | 已规避，不是产品缺陷；但后续审查须注意 |
| R2 | 画布点选面/边（2 次点击均 0 选中） | 需排除坐标/拾取时机/mesh 加载，未能复测（服务器收尾） |
| R3 | 框选（Alt+拖拽）、dock/时间线/参数滑杆拖拽、面板 resize | 允许工具 `seq` 只有 click/hover/type/key/scroll，无 drag op |
| R4 | 导入向导的真实文件选择 | 会打开 OS 文件对话框，headless 不能选文件 |
| R5 | 原生 `title` tooltip 的可视呈现、hover 说明 | headless 截图不含 OS 级 tooltip；仅验证 title/aria 属性存在 |
| R6 | D3 菜单焦点缺陷在新构建（Lead 通报 `index-Hv3InfhY.js`）是否已修 | 本报告证据对应旧 bundle（`index-C3juEmQr.js`，dist 内仍是 `visibility:"hidden"`）；源码已改为 `opacity:0`，需重启后复测 |
| R7 | `click_docks/click.json`（91 控件逐个真实点击，`--each-reload`）仅作辅助：本次运行多数控件 `events=[]`（重载后 `window.__auditState` 探针缺失）+ 重复 testid 重匹配，`delivered=false` 不能判为 dead；有效项：左右 dock 收起/展开、timeline grow/collapse 均 `delivered=true` 且产生新 testid | 结论以 `seq`/`scan` 为准 |

---

## 9. 证据索引（全部位于 `docs/evidence/gui_waves/W9/A4_panels/`）

| 文件/目录 | 内容 |
|---|---|
| `scan_left/` `scan_right/` `scan_timeline/` `scan_status/` | 各区域全控件枚举 + `hitContainsSelf`/`occluderChain` + 单控件 4× 裁剪图 |
| `scan_viewport/` | 视口 39 控件点检（工具条被遮、ViewCube 隐藏面） |
| `scan_shell/` | 全站 215 控件点检（层叠健康度） |
| `scan_dark/` | 深色主题 157 控件点检 |
| `seq_viewport/` `seq_projection/` `seq_frames/` `seq_viewcube/` | 视口 HUD/投影/ViewCube/渲染稳定性（全页截图） |
| `seq_leftdock2/` `seq_leftdock/` `seq_shortcut_leak/` | 左 dock 全交互 + 失败节点 + 快捷键守卫 |
| `seq_rightdock/` `seq_params2/` `seq_commit/` | 右 dock 属性/参数、`@param` 文档、输入校验与提交、tooltip |
| `seq_timeline/` | 时间线 chips/传输/速度/进度/缩放/收起 |
| `seq_status_ctx/` `seq_focus_clip/` | 状态栏字段 + 右键菜单（裁剪/覆盖实测） |
| `seq_layering/` | 菜单/Popover portal、overlay-root、z-index、深浅主题 |
| `seq_palette/` `seq_dialogs2/` `seq_dialog_actions/` `seq_menu_focus/` `seq_menu_probe*/` | 命令面板、四类对话框、菜单焦点缺陷证据 |
| `click_docks/` | 91 控件真实点击（辅助，见 R7） |
| `plans/` | 全部 `seq` 计划 JSON（可复跑） |
| `crops/` | 关键截图裁剪（工具条覆盖、右键菜单裁剪、参数面板、失败节点、palette/dialog、深色） |
| `make_crops.py` | 裁剪脚本（只读原图、只写本目录） |
