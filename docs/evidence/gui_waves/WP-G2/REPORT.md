# WP-G2 · 命令层 / 快捷键 / 命令行 — 交付报告

| 项 | 值 |
|---|---|
| 工作包 | WP-G2（Phase 17 GUI 深度重构 · W3） |
| 状态 | **完成**（`tsc --noEmit` 0 错；全量 `vitest run` 63 文件 / **518 用例** 全绿，其中本 WP 新增 **80 条 / 11 文件**） |
| 日期 | 2026-12-09 |
| 写域 | `apps/workbench-ui/src/commands/**`、`src/shortcuts/**`、`src/features/line-editor/**`、`docs/evidence/gui_waves/WP-G2/**` |
| 依据 | `docs/GUI_OVERHAUL_PLAN.md` §4/§5/§5.1/§7；`docs/evidence/gui_research/03_industrial_cad_ux_patterns.md` §2 全部；`05_kernel_capability_matrix.md` §3.3/§3.8/§6.2；`WP-G0/REPORT.md`（`CommandDescriptor`/primitives/i18n） |
| 规模 | 新增 **32 个文件**（21 个源文件 **6,520 行** + 11 个测试文件 **1,437 行**，`…/logs/quality-greps.log` 有清单） |
| 未触碰 | `cadStore.ts`、`api/**`、`App.tsx`、`layout/**`、`features/{viewport,tree,editor,timeline,inspector,params,delivery,diagnostics}`、G0 冻结目录、`dist/**`、清单、`package.json`；**未跑 cargo、未加依赖** |

---

## 0. 摘要（给 Lead 的 8 行）

1. **一个注册表 + 四入口**已建立：`commands/registry.ts` 是唯一执行权威；菜单条/命令区通过 `commands/shellBus.ts`（G1 冻结的 `CommandBus` 适配）与 `commands/menu.ts`（`MenuItemDescriptor` 适配）接入；⌘K 面板与视口命令行直接消费同一注册表。快捷键走同一条 `dispatch(id)` 链路。
2. **目录 86 条命令**，六类齐全（视图 30 / 面板 4 / 建模 28 / 检查 10 / 交付 8 / 文件 3 / 编辑 4 / 帮助 3），空工作区下 **live 20 / pending 46 / disabled 20** 三态同时成立（`logs/catalog-stats.log`）。
3. **诚实性硬约束可机检**：`requires` 必带 `pendingReason`、`enabled=false` 必带 `disabledReasonKey`、`available()` 必带 `unavailableReason`、`titleKey` 必须能翻译——四条都有测试；pending/disabled 命令**只 toast 原因，绝不执行**（`registry.test.ts` 用 spy 断言 execute 未被调用、store 源码未变）。
4. **建模命令的产物只有一种**：真实 DSL 文本 diff。29 个算子表 + 4 个显式拒绝算子来自 05 §3.3/§3.8；插入语句一律 `let <handle> = [<base> |>] <op>(…);`，参数名逐条对照 `crates/aether-lang/src/evaluator.rs`（其中发现 05 报告的 `nurbs_patch` “control_net” 为简写，真实参数是 `points/nu/nv/degree_*/knots_*/weights`，模板已按源码修正并在 REPORT §7 标注）。
5. **⌘K 面板**实现 03 §2.4 全规格：Ctrl/⌘+K、自动聚焦、精确别名 > 前缀 > 模糊（自实现打分，0 新依赖）、空输入=上下文组+最近 5 条+全目录分组、↑↓/Enter/Tab/⌥Enter/Esc、每行图标/标题/组/快捷键角标/pending 原因、`role=dialog`+combobox/listbox/option+`aria-activedescendant`。
6. **快捷键引擎**：42 条声明式绑定（41 个命令，F1 与 `?` 同绑帮助）、平台自动 Ctrl/⌘、输入框/contenteditable 不劫持（`⌘K` 例外、Esc 放行）、`modal`/`line-editor` 作用域抑制、14 个保留键黑名单（⌘W/⌘N/⌘T/⌘Q/⌘M/⌥F4…）永不绑定；F/S/X 冲突消解写进 `keys.ts` 头注释与帮助面板。
7. **视口命令行**：22px 单行；三种输入（模式命令 / DSL 直写 / pending 参数追问）；DSL 先校验后写（未知算子给 `drill_hole` 之类建议、括号不平衡拒绝、显式拒绝算子给后端原因），成功时 `setSourceCode` + `syncWithBackend` 真实求值；Tab 补全命令/算子/参数名、↑ 历史、Esc 清空、错误行内红字。
8. **与并行 WP 的接口已对齐**：`hostContract.test.ts` 用编译期断言证明 G3 `features/viewport/hostAdapter.ts` 的 `ViewportHostApi` 可赋给 G2 `ViewportCommandApi`（`StandardView` 已统一为 G3 的 `iso`）；G1 `layout/commandBus.ts` 的 `CommandBus` 由 `shellBus.ts` 实现并把 G1 临时 id（`menu.open`/`view.isometric`/`model.surface`/`deliver.export`…）映射到真实命令，未实现 id 返回“未实现”原因而非假成功。

---

## 1. 交付物清单

### 1.1 `src/commands/`（18 源 + 7 测试）

| 文件 | 行数 | 用途 |
|---|---:|---|
| `types.ts` | 207 | `Command`（基于 G0 `CommandDescriptor` 的扩展：`requires`/`pendingReason`/`available`/`unavailableReason`/`group`/`aliases`/`arguments`/`statusKind`）、三态 `CommandState`（含六态契约 `StatusKind` 映射）、`DispatchResult` |
| `registry.ts` | 452 | 注册/覆盖/校验、三态解析、`dispatch`（pending/disabled/failed 统一提示）、搜索/目录排序、最近使用（localStorage 记忆 12 条）、`subscribe/version` 与 React hooks |
| `catalog.ts` | 1567 | **86 条命令目录**（六组）；建模命令→DSL 插入；导出/保存/打开/度量等 live 命令；上下文命令生成器；命令区 14 条；统计函数 |
| `dsl.ts` | 646 | 29 个真实算子 + 6 个别名 + 4 个显式拒绝；语句规划（唯一 handle、`;`/换行语义、括号校验、上游实体检测）；`suggestOperator` |
| `apply.ts` | 146 | 唯一写源码入口：plan → `setSourceCode` → 条件式 `syncWithBackend`（mock 本地重建；live 由 setSourceCode 触发；offline/error 显式同步）；失败保留源码并给后端原因 |
| `search.ts` | 221 | 纯函数排序：1000 精确别名 > 980 id > 960 标题 > 900/880/860/840/820 前缀 > 700 子串 > 500 模糊（gap 罚分）+ 最近/live 加权；空查询目录序 |
| `messages.ts` | 549 | G2 自有 zh-CN/en 词典（`cmd.*`，en 全量镜像，漏译=编译错）；解析顺序 G2 词典 → G0 `t()` → key |
| `host.ts` | 228 | 跨 WP 注入缝：`setCommandHost({viewport,panels,timeline,commandBar,history,selection,tree,inspector,delivery,diagnostics,settings,units,filter,mcp})`、合并、订阅 |
| `overlays.ts` | 110 | 面板/帮助/关于三浮层状态（`useSyncExternalStore`，单 `aria-modal`） |
| `feedback.ts` | 47 | 命令→toast 通知通道（`CommandLayer` 用 `useToast` 绑定；未挂载时丢弃，不伪造） |
| `CommandPalette.tsx` | 352 | ⌘K 面板（见 §4） |
| `help.tsx` | 217 | 快捷键总表（分组表格：命令/快捷键/状态 + 冲突消解 + 可搜索，Esc 关闭）+ 关于对话框 |
| `CommandLayer.tsx` | 83 | 挂载点：快捷键监听 + 浮层 + host/notifier 绑定 |
| `icons.ts` | 130 | lucide 名称→组件解析（`CommandDescriptor.icon` 是名字不是组件），未知名字回退安全 |
| `menu.ts` | 69 | `MenuItemDescriptor` / 命令区条目适配（pending→disabled+原因） |
| `shellBus.ts` | 105 | G1 `CommandBus` 实现 + 21 条 shell id 别名映射 + 未实现 id 的诚实原因 |
| `transfer.ts` | 98 | 真实下载（Blob→objectURL，jsdom 回退 data URL）与剪贴板（失败→显示文本，绝不谎报已复制） |
| `*.test.ts(x)` ×7 | 1,034 | 见 §8 |

### 1.2 `src/shortcuts/`（2 源 + 2 测试）

| 文件 | 行数 | 用途 |
|---|---:|---|
| `keys.ts` | 539 | chord 解析/归一化/平台格式、保留键黑名单（14）、`KEY_BINDINGS`（42）、`KEYMAP` 派生、冲突检测、`assertKeymapValid`；**冲突消解与禁绑理由写在文件头** |
| `useShortcuts.ts` | 190 | 作用域栈（`modal` > `line-editor`）、typing guard（IME/输入框/contenteditable）、`A→registry.dispatch` |
| `keys.test.ts` / `useShortcuts.test.tsx` | 230 | 见 §8 |

### 1.3 `src/features/line-editor/`（2 源 + 2 测试）

| 文件 | 行数 | 用途 |
|---|---:|---|
| `parse.ts` | 272 | 6 个模式命令表、`parseLine`（三态返回：empty/dispatch/dsl/error）、Tab 补全（命令/算子/参数/模式值） |
| `LineEditor.tsx` | 292 | 22px 单行组件（自包含，placement 由外壳给）；执行/历史/补全/行内红字/元信息（L 行数·步号） |
| `parse.test.ts` / `LineEditor.test.tsx` | 225 | 见 §8 |

### 1.4 证据

`docs/evidence/gui_waves/WP-G2/logs/`：`tsc.log`、`vitest.log`（全绿原始输出 + 退出码）、`catalog-stats.log`（86 条/三态/id 清单）、`command-catalog-table.md`（机器生成的目录表原文）、`quality-greps.log`（零 hex/零外链/依赖与 dist 未动/文件清单）。

---

## 2. 命令目录表（86 条）

> 机器生成，`logs/command-catalog-table.md` 为原文；“状态”列为**空工作区**下的真实解析结果（有模型/接线后会翻转），不是硬编码。

| id | 标题 | 分类 | 显示组 | 快捷键(mac) | 状态(空工作区) | 依赖 WP |
|---|---|---|---|---|---|---|
| `view.fit` | 适配视图 | view | view | F | pending | G3 |
| `view.reset` | 重置视图 | view | view | — | pending | G3 |
| `view.zoomIn` | 放大 | view | view | — | pending | G3 |
| `view.zoomOut` | 缩小 | view | view | — | pending | G3 |
| `view.front` | 前视 | view | view | 1 | pending | G3 |
| `view.top` | 顶视 | view | view | 2 | pending | G3 |
| `view.right` | 右视 | view | view | 3 | pending | G3 |
| `view.iso` | 等轴测 | view | view | 4 | pending | G3 |
| `view.back` | 后视 | view | view | 5 | pending | G3 |
| `view.left` | 左视 | view | view | 6 | pending | G3 |
| `view.bottom` | 底视 | view | view | 7 | pending | G3 |
| `view.display.cycle` | 循环显示样式 | view | view | W | pending | G3 |
| `view.display.shaded` | 显示样式：着色 | view | view | — | pending | G3 |
| `view.display.edges` | 显示样式：着色 + 边 | view | view | — | pending | G3 |
| `view.display.wire` | 显示样式：线框 | view | view | — | pending | G3 |
| `view.display.transparent` | 显示样式：透明 | view | view | — | pending | G3 |
| `view.section.toggle` | 剖切开关 | view | view | X | pending | G3 |
| `view.section.flip` | 剖切：翻转侧 | view | view | ⇧X | pending | G3 |
| `view.section.on` | 剖切：开 | view | view | — | pending | G3 |
| `view.section.off` | 剖切：关 | view | view | — | pending | G3 |
| `view.viewcube.toggle` | 视图立方显隐 | view | view | V | pending | G3 |
| `view.units.mm` | 显示单位：毫米 | view | view | — | pending | G1 |
| `view.units.in` | 显示单位：英寸 | view | view | — | pending | G1 |
| `view.filter.face` | 拾取过滤：面 | view | view | — | pending | G3 |
| `view.filter.edge` | 拾取过滤：边 | view | view | — | pending | G3 |
| `view.fullscreen` | 全屏 | view | view | — | live | — |
| `panel.left.toggle` | 面板：设计历史（左） | view | panel | — | pending | G1 |
| `panel.right.toggle` | 面板：属性检查器（右） | view | panel | — | pending | G1 |
| `panel.timeline.toggle` | 时间线抽屉 | view | panel | ⌘J | pending | G4 |
| `panel.commandbar.toggle` | 命令区 | view | panel | ⇧⌘T | pending | G1 |
| `file.open` | 打开 .aether… | file | file | ⌘O | live | — |
| `file.saveCopy` | 保存 .aether 副本 | file | file | ⌘S | live | — |
| `settings.preferences` | 设置… | file | file | — | pending | G1 |
| `edit.undo` | 撤销 | edit | edit | ⌘Z | pending | G4 |
| `edit.redo` | 重做 | edit | edit | ⇧⌘Z | pending | G4 |
| `edit.deleteFeature` | 删除选中特征 | edit | edit | ⌫ | pending | G4 |
| `edit.rollback` | 回滚到选中步 | edit | edit | ⇧R | pending | G4 |
| `model.boolean` | 布尔…（并/减/交） | model | model | B | live | — |
| `model.boolean.union` | 并集 | model | model | — | disabled | — |
| `model.boolean.subtract` | 差集 | model | model | — | disabled | — |
| `model.boolean.intersect` | 交集 | model | model | — | disabled | — |
| `model.hole` | 打孔 | model | model | H | disabled | — |
| `model.counterbore` | 沉头孔（counterbore） | model | model | — | disabled | — |
| `model.shell` | 抽壳 | model | model | ⇧S | disabled | — |
| `model.fillet` | 圆角 | model | model | R | disabled | — |
| `model.chamfer` | 倒角 | model | model | C | disabled | — |
| `model.pattern` | 阵列…（线性/圆周） | model | model | P | live | — |
| `model.pattern.linear` | 线性阵列（linear_pattern） | model | model | — | disabled | — |
| `model.pattern.circular` | 圆周阵列（pattern_circular） | model | model | — | disabled | — |
| `model.mirror` | 镜像 | model | model | M | disabled | — |
| `model.nurbs` | NURBS 曲面（nurbs_patch） | model | model | N | live | — |
| `model.gear` | 齿轮（标准渐开线 gear） | model | model | ⇧G | live | — |
| `model.thread` | 螺纹（真螺旋牙 thread） | model | model | ⇧T | live | — |
| `model.helix` | 螺旋扫掠（helix） | model | model | — | live | — |
| `model.box` | 长方体（box） | model | model | — | live | — |
| `model.cylinder` | 圆柱（cylinder） | model | model | — | live | — |
| `model.sphere` | 球（sphere） | model | model | — | live | — |
| `model.extrude` | 拉伸 | model | model | — | live | — |
| `model.revolve` | 旋转 | model | model | — | live | — |
| `model.sweep` | 扫掠（sweep，L 形固定路径） | model | model | — | live | — |
| `model.loft` | 放样（loft_g3，3 段固定截面） | model | model | — | live | — |
| `model.rib` | 筋板（rib） | model | model | — | disabled | — |
| `model.rebuild` | 重新求值（重建） | model | model | — | live | — |
| `model.mate` | 装配约束（mate） | model | model | A | disabled | — |
| `model.insertComponent` | 插入组件 | model | model | ⇧A | disabled | — |
| `inspect.measure` | 测量 | inspect | inspect | ⇧M | pending | G3 |
| `inspect.dfm` | DFM 可制造性检查 | inspect | inspect | D | pending | G6 |
| `inspect.massProperties` | 质量属性（体积/面积/质心） | inspect | inspect | — | disabled | — |
| `inspect.watertight` | 水密检查（快照标志） | inspect | inspect | — | disabled | — |
| `inspect.parameters` | 参数 | inspect | inspect | — | pending | G5 |
| `inspect.material` | 材料与密度 | inspect | inspect | — | pending | G5 |
| `inspect.tolerance` | 公差与检验计划 | inspect | inspect | — | pending | G5 |
| `inspect.tree` | 设计历史 | inspect | inspect | — | pending | G4 |
| `inspect.designTable` | 设计表 / 参数扫描 | inspect | inspect | ⇧⌘P | pending | G6 |
| `inspect.interference` | 干涉检查 | inspect | inspect | I | disabled | — |
| `deliver.export.stp` | 导出 STEP（.stp） | deliver | deliver | E | disabled | — |
| `deliver.export.stl` | 导出 STL（ASCII） | deliver | deliver | — | disabled | — |
| `deliver.export.igs` | 导出 IGES（.igs） | deliver | deliver | — | disabled | — |
| `deliver.export.panel` | 导出面板（真实探测） | deliver | deliver | ⌘E | pending | G6 |
| `deliver.drawing` | 导出图纸（DXF / SVG） | deliver | deliver | ⇧E | pending | G6 |
| `deliver.import` | 导入… | deliver | deliver | — | pending | G6 |
| `deliver.diagnostics` | 诊断中心 | deliver | deliver | — | pending | G6 |
| `deliver.capabilities` | 能力清单（tools/list 实时） | deliver | deliver | — | pending | G6 |
| `help.palette` | 命令面板 | help | help | ⌘K | live | — |
| `help.shortcuts` | 键盘快捷键 | help | help | F1 | live | — |
| `help.about` | 关于 AETHER-CAD | help | help | — | live | — |
| `context.face.metrics` | 复制选中面度量（真实快照数据） | inspect | context | — | live* | — |
| `context.faces.centroidDistance` | 选中两面质心间距（近似） | inspect | context | — | live* | — |
| `context.faces.minDistance` | 选中两面最近距离（需测量） | inspect | context | — | pending* | G3 |
| `context.face.inspect` | 在检查器中查看选中面 | inspect | context | — | pending* | G5 |

\* 上下文命令按选择动态生成，仅在 `selectedFaceIds`/`hoveredFaceId` 非空时出现；live 条件为“当前快照确有该面元数据”（`face_id` 过期即 disabled+原因）。

**分组统计**（`logs/catalog-stats.log`）：`view` 26（含 panel 4）/ `model` 28 / `inspect` 10 / `deliver` 8 / `file` 3 / `edit` 4 / `help` 3 = **86**；空工作区 `live 20 / pending 46 / disabled 20`。

---

## 3. 注册表与执行语义

### 3.1 注册与校验（`registry.ts`）

- `register(cmd | cmd[])`：同 id **覆盖**（测试覆盖该语义）；注册时校验，失败抛错（编程错误不静默）：
  1. `id`/`titleKey` 必填；
  2. `enabled === false` ⇒ `disabledReasonKey` 必填（G0 契约诚实规则）；
  3. `requires.length > 0` ⇒ `pendingReason` 必填；
  4. `available` 存在 ⇒ `unavailableReason` 必填；
  5. `requires[].isAvailable` 必须是函数（禁止硬编码 true）。
- 模块启动时 `assertBindingsResolve()`：`KEYMAP` 的每个 id 必须在注册表存在，且 keymap 本身通过 `assertKeymapValid()`（语法/保留键/重复 chord），否则直接抛错——不会出现“帮助面板宣传了死键”。

### 3.2 三态解析（每次调用实时求值，不缓存）

```
disabled? （descriptor.enabled === false）            → {kind:"disabled", statusKind:"refused"|自定义}
  ↓ 否
requires[] 任一 isAvailable() === false（含抛错→false） → {kind:"pending", statusKind:"unknown"}
  ↓ 全部可用
available() === false（含抛错→false）                  → {kind:"disabled", statusKind:"refused"}
  ↓
{kind:"live", statusKind:"live", shortcut: 平台格式化键帽}
```

- `statusKind` 使用 Lead 扩展后的**六态** `StatusKind`：`model.mate`/`model.insertComponent`/`inspect.interference` 显式标 `library-only`（crate 有、产品不可达）；接线缺失是灰色 `unknown`（永不当绿）；上下文不可用是 `refused`（带原因）。
- `requires[].isAvailable` 一律查询 `commands/host.ts` 的**已注册宿主函数**（`typeof host.viewport?.fit === "function"`），因此 pending 命令在 G3/G1/G4/G5/G6 注册宿主的那一刻自动变 live，无需改目录。

### 3.3 dispatch（唯一执行入口）

| 结果 | 行为 |
|---|---|
| `live` | 执行 `execute()`；异常被捕获为 `failed`（error toast，含命令名+原因）；成功 → 记入最近使用 |
| `pending` | **不执行**；toast `warning`「命令尚未接线」+ 命令名 + `pendingReason` 译文；返回 `{outcome:"pending",reason}` |
| `disabled` | **不执行**；toast「命令当前不可用」+ 原因 |
| `missing` | 返回 `unknown command` 文案，不抛错 |
| `failed` | 捕获异常 → `error` toast，返回原始 error 文本 |

所有入口（快捷键、⌘K、菜单、命令区、命令行）只拿 `DispatchResult` 做呈现，**没有任何入口能绕过三态门**。通知通道未挂载时（单测）静默丢弃，不伪造成功。

### 3.4 最近使用

`markRecent(id)`：去重置顶、上限 12、持久化 `localStorage["aether.commands.recent"]`（try/catch，隐私模式退化为会话内）；面板空输入显示最近 5 条，帮助表不显示最近。

---

## 4. ⌘K 命令面板规格（`CommandPalette.tsx`）

### 4.1 结构与 a11y

- `createPortal` 到 `<body>`；外层遮罩 `.mat-scrim` + `z-modal`；内层 `role="dialog" aria-modal="true" aria-label="命令面板"`。
- 输入框：`role="combobox" aria-expanded aria-controls=<listbox> aria-autocomplete="list" aria-activedescendant=<active option id>`；列表 `role="listbox"`，行 `role="option" aria-selected data-state data-command-id`。
- 打开时焦点移入输入框（光标置尾），Esc 关闭并阻止冒泡；点击遮罩关闭；↑↓/Home/End 移动（跳过禁用？**不跳过**——禁用行要能被查看/听到原因），Enter 执行，Tab 参数提示，⌥Enter 执行并保留。
- pending/disabled 行：`StatusPill`（compact，六态）+ `data-testid="command-palette-reason"` 的原因文本；行 `aria-disabled`。**执行 pending/disabled 时面板保持打开**（原因就是答案），只有 `executed`/`failed` 才关闭。

### 4.2 排序规则（自实现，无依赖；`search.ts` 有明确分值表）

| 档 | 分值 | 例子 |
|---|---:|---|
| 精确别名 | 1000 | `bool` → 布尔并/减/交 |
| 精确 id | 980 | `view.fit` |
| 精确标题 | 960 | `适配视图` |
| 标题前缀 / 标题词前缀 | 900 / 840 | `剖切` → 剖切开关/flip… |
| 别名前缀 / 关键词前缀 / id 前缀 | 880 / 860 / 820 | `stp`、`export` |
| 子串 | 700 | `导出` 命中交付命令 |
| 模糊子序列（gap 罚分） | 300–500 | `bll` → boolean… |
| 加权 | 最近 +40（按序衰减）/ live +20 / pending +5 / disabled 0 | |
| 平票 | 状态 live<pending<disabled → 标题短 → id 字典序（完全确定） | |

### 4.3 分组

- 空输入：**上下文**（有选择时）→ **最近使用**（≤5）→ 按显示组（视图/面板/建模/检查/交付/文件/编辑/帮助）。
- 有输入：上下文组（标题命中的）→ **搜索结果**（按分数混合排序，保持排序纯度）。

### 4.4 上下文命令（预选对象改写结果）

`getContextCommands({selectedFaceIds, hoveredFaceId})` 动态生成：
- 选中 ≥1 面 → `context.face.metrics`（复制面 F/id/类型/面积/质心/法向，**真实快照数据**，剪贴板不可用则显示文本）；
- 选中 ≥2 面 → `context.faces.centroidDistance`（**真实计算，但明确标注“近似：质心/面积元数据，不是最近距离”**）+ `context.faces.minDistance`（**pending G3**，诚实分级）；
- 仅 hover → `context.face.inspect`（pending G5 inspector.focusFace）。

---

## 5. 快捷键表与冲突消解（`shortcuts/keys.ts`）

### 5.1 声明式绑定（42 条 / 41 命令；F1 与 `?` 同绑帮助）

| 域 | 绑定 |
|---|---|
| 全局 | `⌘K` 面板（输入框内、浮层内均可用）· `F1`/`?` 快捷键表 · `⌘O` 打开 · `⌘S` 保存副本 · `⌘Z` 撤销 · `⇧⌘Z` 重做 |
| 视图（视口键位） | `F` 适配 · `1`前 `2`顶 `3`右 `4`等轴测 `5`后 `6`左 `7`底 · `X` 剖切 · `⇧X` 翻转 · `W` 显示样式循环 · `V` 视图立方 · `⌫` 删除特征 · `⇧R` 回滚 |
| 面板 | `⌘J` 时间线抽屉 · `⌘⇧T` 命令区 |
| 建模（单键=插入真实 DSL） | `B` 布尔（打开面板选并/减/交）· `H` 打孔 · `⇧S` 抽壳 · `R` 圆角 · `C` 倒角 · `P` 阵列 · `M` 镜像 · `N` NURBS · `⇧G` 齿轮 · `⇧T` 螺纹 |
| 装配（诚实拒绝） | `A` 装配约束 · `⇧A` 插入组件（均为 `disabled` + 05 §3.9 原因） |
| 检查/交付 | `⇧M` 测量 · `D` DFM · `I` 干涉 · `⌘⇧P` 设计表 · `E` 导出 STEP · `⇧E` 图纸 · `⌘E` 导出面板 |

平台自动：macOS 用 `⌘` 匹配/显示，其他平台用 `Ctrl` 匹配、显示 `Ctrl+X`（`formatChord` / `normalizeKeyboardEvent` 有测试）。

### 5.2 冲突消解（写进 `keys.ts` 文件头，测试固定）

1. **`F` = Fit（适配），不是 Fillet**：视口导航频率 ≫ 圆角，且 SolidWorks/Onshape 同；Fusion 的 F=Fillet 让位，圆角用 `R`（Radius），面板仍显示「圆角」。
2. **`S` = 命令面板**，不是 Shell：对齐 SolidWorks 快捷栏/Fusion 搜索的既有共识；抽壳用 `⇧S`。
3. **`X` = 剖切**，不是命令搜索：搜索已由 `⌘K` 承担；剖切是视口内高频动作（不复用 Shapr3D 的 X=搜索）。
4. **保留键不绑定**（14 条黑名单，`RESERVED_CHORDS` 带原因）：`⌘W`/`⇧⌘W`/`⌘Q`/`⌘T`/`⌘N`/`⌘M`/`⌥F4`/`⌘H`/`⌃⌘F`/`⌘R`/`⇧⌘R`/`F5`/`⌘P`/`F11`——Chromium `--app` 窗口层/系统截获，页面收不到 `keydown`；`findKeyBinding()` 即使被误注入也拒绝。
5. **无任何命令需要两个修饰键**；`⌘` 组合只给文件/全局（帮助面板末行也写明）。
6. `⌘⇧T` 按计划保留给命令区（`--app` 无标签条，与“重开标签”不冲突）。

### 5.3 typing guard 与作用域

- 输入框/文本域/select/contenteditable 中一律不劫持；**两个例外**：`⌘K` 仍开面板（贴近 macOS）、`Esc` 不绑定因而放行给组件（面板关闭/命令行清空/对话框关闭）。
- IME composing / keyCode 229 / `defaultPrevented` 全部忽略。
- 作用域：`modal`（任一浮层打开）只允许 `allowInModal` 绑定（⌘K、F1 之外全抑制）；`line-editor` 激活时抑制 `viewport` 域单键（即使事件目标不是输入框）。

---

## 6. 视口命令行（`features/line-editor/`）

### 6.1 形态

- 22px 单行（`h-control-sm` 令牌），自包含组件，不 import 视口内部；Lead 用 `className` 定位（默认 `w-[min(560px,100%)]`），示例见 §11。
- 左 `›`、输入框、右侧元信息 `L{行数} · 步 {n}`；消息浮在行上方（错误 `role="alert"` 红字 / 成功/提示 `role="status"`），**单行高度不变**。

### 6.2 三种输入语义

| # | 输入 | 语义 | 示例 |
|---|---|---|---|
| ① | 模式命令 | `parseLine` → 注册表 `dispatch`；pending 立即在行内显示「该命令尚未接线：<原因>」；live 则真实调用宿主（测试用 `setCommandHost({viewport:{setDisplayStyle}})` 断言 `"edges"` 被调用） | `style shaded` `section on\|off\|flip` `units mm\|in` `filter face\|edge` `fit` `view front\|top\|right\|iso` |
| ② | DSL 直写 | 以 `identifier(` 开头 → `planRawStatement` 校验（算子在表内、非拒绝项、括号平衡、需要上游时源码必须有 `let` 句柄）→ `applySourceEdit`：`setSourceCode` + `syncWithBackend`；成功清空输入并提示 handle/op；失败**不写源码** | `box(dx = 10mm, dy = 20mm, dz = 30mm)`、`fillet(radius = 3mm)`（自动 `let fillet_N = <lastHandle> \|> fillet(…)`） |
| ③ | 参数追问 | 命令 pending → 行内「该命令尚未接线」；`arguments` 已为目录中 7 个参数化命令声明，Tab/未来补参流程可直接复用 | `section`（无参时 toggle）、`style`（无参循环） |

### 6.3 编辑辅助

- **Tab 补全**：首词（模式名/命令 id/别名/DSL 算子，算子在补全时自动带 `(`）；模式值（`section o` → on/off）；DSL 参数名（`fillet(ra` → `fillet(radius = `）；同一上下文重复 Tab 循环候选并显示 `第 i/n 个候选`。
- **↑/↓ 历史**（50 条，去连续重复）；**Esc** 清空输入与消息；输入变化清掉旧错误；错误永不发送。

### 6.4 诚实边界（行内可见）

| 情况 | 行内文案（zh-CN） |
|---|---|
| 未知算子 | 「DSL 不支持 `hole`（见能力表 05 §3.3 的 29 个真实算子）（是否要输入 `drill_hole`？）」 |
| 显式拒绝算子 | 「DSL 显式拒绝 `sheetmetal_flange`：内核显式拒绝…（05 §3.8）」 |
| 无上游实体 | 「未找到上游实体：先插入一个基本体（如 `box(...)`），再追加特征」 |
| 括号不平衡 | 「括号不匹配，未发送：…」 |
| 内核拒绝本次修改 | 「内核拒绝本次修改（源码已保留）：<后端原因>」 |

---

## 7. DSL 算子表与插入语义（`commands/dsl.ts`）

- **29 个真实算子**（05 §3.3，含 6 个别名）：box/extrude/revolve/sweep/cylinder/sphere/cone(frustum)/torus/nurbs_patch/nurbs_surface/gear(involute_gear)/helix(helical_sweep)/thread(metric_thread)/boolean_union/boolean_intersect/boolean_subtract/drill_hole(hole_wizard)/counterbore/pattern_circular/linear_pattern/mirror/translate/rotate/scale/rib/fillet/chamfer/shell/loft_g3(blend_surface)。
- **4 个显式拒绝**（05 §3.8）：`sheetmetal_flange` / `route_tube_ybc` / `unfold_dxf` / `export_stp`，各带后端原因与替代方案；不可成为按钮。
- 插入模板逐条对照 `evaluator.rs` 参数名（例：`drill_hole(center, diameter, depth, axis)`；`counterbore(center, cbore_diam, cbore_depth, bore_diam, bore_depth)`；`pattern_circular(count, pcd, hole_diam, center, depth)`；`shell(open_faces, thickness)`；`nurbs_patch(points, nu, nv, degree_u, degree_v, thickness)`）。
- **需要上游的算子**（05 §3.3 `cur_handle` 语义）：boolean_*/drill_hole/counterbore/pattern_*/mirror/translate/rotate/scale/rib/fillet/chamfer/shell —— 只允许 `let x = <lastHandle> |> op(…);`；源码没有命名实体时 **拒绝插入**（`available=false` + 原因，或在命令行报错），不写一条必定失败的语句。
- **基本体/扫掠/NURBS/齿轮/螺旋/螺纹/loft** 忽略上游：插入为独立 `let x = op(…);`（不再画蛇添足地 `|> base`，测试固定）。
- 每条插入：`let <op>_N` 唯一命名（扫源码避让）、`;` 语义单分号、纯尾部换行；错误全部显式（未知/拒绝/无上游/括号/空）。
- 诚实注记（`noteKey`）：sweep 路径是硬编码 L 形、loft 3 段固定截面、shell 局部壁厚缺陷、NURBS 实验性、螺纹/齿轮体积 not_covered——插入成功的 toast 会附带该注记。

---

## 8. 测试清单（新增 80 条 / 11 文件；全量 518 条）

| 文件 | 条数 | 覆盖点（对应任务书 E 的必测项） |
|---|---:|---|
| `commands/registry.test.ts` | 14 | 注册/覆盖、三条校验规则、三态解析（pending→宿主注册→live）、disabled 原因、**dispatch pending 不执行 execute**、disabled 不执行、live 成功后记最近、异常→failed、未知 id、搜索排序（别名 > 关键词前缀、非匹配剔除）、最近使用持久化+恢复、keymap 全解析 |
| `commands/catalog.test.ts` | 9 | ≥30 命令/六组、每条 pending/disabled 都有原因、三态并存、keymap id 全存在、**每条标题都能翻译**（防 `cmd.foo` 泄漏）、建模命令来自真实算子、命令区 12–16、上下文组+测量 pending/度量 live、pending dispatch 不改文档 |
| `commands/dsl.test.ts` | 12 | 29 算子对齐 05、`hole` 不存在且建议 `drill_hole`、4 拒绝项、空源插入基本体、特征管道插入、无上游拒绝、未知建议、nurbs 真实参数（非 control_net）、自由 DSL 包裹+唯一句柄、括号/未知拒绝、辅助函数、`;`/换行语义 |
| `commands/CommandPalette.test.tsx` | 7 | Ctrl+K 打开+聚焦+Esc 关闭、标题/别名过滤、**pending 显示原因且不执行/不改源码**、Enter 执行 live 并关闭、⌥Enter 保留+最近组、选中面上下文组、Tab 参数提示 |
| `commands/help.test.tsx` | 2 | F1 打开+全命令行+pending 原因+冲突说明、搜索过滤、Esc 关闭 |
| `commands/hostContract.test.ts` | 3 | **G3 `ViewportHostApi` 编译期可赋给 G2 `ViewportCommandApi`**、G3 形状宿主使 pending→live、标准视图经宿主恰好执行一次（`iso`） |
| `commands/shellBus.test.ts` | 5 | G1 临时 id→真实 id 映射、live/pending/未实现三态原因、run 对 pending 只发通知、别名目标都存在、subscribe 生效 |
| `shortcuts/keys.test.ts` | 7 | 平台键帽（⌘/Ctrl/⇧⌘Z）、mod 映射（mac meta / 其他 ctrl）、事件→绑定、14 保留键不可绑定、无冲突+校验器、chord 规范化、F/S/X 与 ⇧S/⇧E/F1/? 决策固定 |
| `shortcuts/useShortcuts.test.tsx` | 7 | 事件派发+preventDefault、**输入框不劫持（⌘K 例外）**、IME/defaultPrevented、作用域抑制（line-editor/modal，⌘K 在 modal 可用）、保留键不出队+F1、typing target 判定、hook 挂载/卸载 |
| `features/line-editor/parse.test.ts` | 8 | 模式命令映射、无参 toggle、DSL 识别、错误、补全命令/模式值/参数/无候选 |
| `features/line-editor/LineEditor.test.tsx` | 6 | **模式命令派发（pending 行内说明）**、宿主注册后真实调用、**DSL 插入真实改 store.sourceCode 并 POST /api/evaluate（mock fetch）**、**非法算子拒绝且源码不变**、历史 ↑/↓、Tab 补全+Esc |
| **合计** | **80** | 全绿；`logs/vitest.log` 为全量原始输出 |

> 老测试未删改；`registry.test.ts` 中保留一条 `[i18n] missing key` 的 DEV 警告属预期（测试用自定义 titleKey 测排序），已在日志中可见。

---

## 9. 实测命令与输出（本机 Windows 11 / MSYS bash / node v24.21.0）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit   # → 0 行输出，exit 0（logs/tsc.log）
node "$PNPM" --dir apps/workbench-ui exec vitest run     # → 63 文件 / 518 passed，exit 0（logs/vitest.log）
```

| 步骤 | 实测 | 结果 |
|---|---|---|
| `tsc --noEmit` | 无输出（约 2s） | **0 错**，exit 0 |
| `vitest run`（全量） | 63 文件 / **518 用例** / 7.9s | **518 passed**，exit 0 |
| 其中本 WP 新增 | 11 文件 / 80 用例 / 2.6s | 80 passed |
| 目录统计 | `logs/catalog-stats.log` | 86 条；live 20 / pending 46 / disabled 20；42 绑定/41 命令/14 保留键；29 算子+4 拒绝；6 模式；命令区 14 |

> 未执行（按任务约束）：`vite build`、dist 重建、清单重生成、`cargo build/test`——这些属 Lead 集成/G7；本 WP 未改 `dist/**`、`prebuilt.integrity.sha256`、`package.json`/lock（`logs/quality-greps.log` §1 断言为空）。

---

## 10. 未接线清单与原因（46 pending + 20 disabled，`logs/catalog-stats.log` 有完整 id）

| 依赖 | 命令（示例/全量见日志） | UI 原因文案（zh-CN，节选） |
|---|---|---|
| **G3 视口引擎** | 视图 20 条（fit/reset/zoom/1..7/显示四档+循环/剖切开关+翻转+on-off/立方）、`view.filter.face\|edge`、`inspect.measure`、`context.faces.minDistance`、`context.face.inspect` 的 measure 部分 | 「视口引擎 G3 接线后可用（G1 外壳调用 `setCommandHost({ viewport })`）」 |
| **G1 外壳** | 面板 4 条（左/右/时间线/命令区）、`settings.preferences`、`view.units.mm\|in` | 「外壳 G1 面板宿主接线后可用（`setCommandHost({ panels })`）」 |
| **G4 特征树/历史** | `edit.undo/redo`、`edit.deleteFeature`、`edit.rollback`、`inspect.tree` | 「历史层 G4 接线后可用（undo/redo 文本事务）」 |
| **G5 检查器** | `inspect.parameters/material/tolerance` | 「检查器 G5 接线后可用」 |
| **G6 MCP/交付** | `inspect.dfm`、`inspect.designTable`、`deliver.export.panel/drawing/import/diagnostics/capabilities` | 「MCP 网关 G6（`/api/mcp` 29 工具）接线后可用」 |
| **显式拒绝（非 pending）** | `model.mate`、`model.insertComponent`（library-only）；`inspect.interference`（library-only）；`deliver.export.igs`（refused） | 「单件求值路径显式拒绝装配 DSL（05 §3.9）」/「干涉检查为 library-only（05 §4.5）」/「IGES 仅 analytic-owned 句柄可用；当前 occt 构建不保证（05 §2.3）」 |
| **上下文不可用（非接线）** | 建模特征 12 条（源码无 `let` 句柄时）、`inspect.massProperties`/`watertight`（无快照）、`deliver.export.stp/stl`（源码为空） | 「未找到上游实体：先插入一个基本体」/「当前没有求值快照」/「源码为空：没有可导出的模型」 |

> 关键：以上全部是**运行时解析**出来的，不是静态标注——宿主一注册、模型一求值，对应命令立刻变 live（`hostContract.test.ts` 已证）。

---

## 11. 集成说明（Lead 在新外壳里的落点）

### 11.1 挂载 `<CommandLayer/>`（必做，一次）

```tsx
// App.tsx / 新外壳根部（在 AppProviders 内，ToastProvider 必须已挂载）
import { CommandLayer } from "./commands/CommandLayer";
import { setCommandHost } from "./commands/host";
import { commandBus } from "./commands/shellBus";
import { createViewportHostApi, createViewportHostFilterApi } from "./features/viewport";

const commandHost = useMemo<CommandHost>(() => ({
  // G1 面板宿主（uiStore 已有现成 action）
  panels: { toggle: (slot) => slot === "bottom"
    ? useUiStore.getState().toggleTimeline()
    : useUiStore.getState().toggleDock(slot) },
  commandBar: { toggle: () => useUiStore.getState().toggleCommandBar() },
  timeline: { toggleDrawer: () => useUiStore.getState().toggleTimeline() },
  // G3 视口宿主：G3 已按本契约写好适配器，直接注入
  // viewport: engine ? createViewportHostApi(engine) : undefined,
  // filter:   engine ? createViewportHostFilterApi(engine) : undefined,
}), [engine]);

<AppShell commandBus={commandBus} />   {/* G1 仍是自己的渲染；bus 提供真实执行 */}
<CommandLayer host={commandHost} />    {/* 快捷键 + ⌘K + 帮助 + 关于 */}
```

- `host` 必须是**稳定引用**（`useMemo`），否则每次渲染会重注册宿主；不传 = 不动现有宿主，传 `null` = 清空。
- `<CommandLayer/>` 内部已用 `useToast()` 绑定命令通知、用 `setCommandNotifier`，并在卸载时反注册，不会留下“假 live”。
- G1 的 `commandBus` 适配：`import { commandBus } from "./commands/shellBus"`，然后 `<AppShell commandBus={commandBus} />`；AppBar 的「⌘K」按钮（`COMMAND_PALETTE_OPEN`）会经别名映射打开真实面板，菜单条里的 pending 项会显示原因。

### 11.2 挂载 `<LineEditor/>`（视口左下，条件：视口容器为 `position: relative`）

```tsx
<div className="relative h-full">
  <Viewport3D />
  <LineEditor className="absolute bottom-2 left-2 z-popover w-[min(560px,100%)]" />
</div>
```

- 组件自包含（不依赖视口内部）；22px 单行；建议只在模型/编辑阶段显示，读图阶段可隐藏。
- 若 Lead 想统一命令入口，可把 `onExecuted` 接到状态栏消息。

### 11.3 已知集成冲突（需 Lead 决策，非 G2 写域）

1. **G3 自带单键处理 + 键位顺序不同**：`features/viewport/viewportCommands.ts` 在视口聚焦时自己处理 `F/1..7/X/W/V` 并 `stopPropagation`（视口聚焦时 G2 全局层收不到，双方不会双执行）；但它把 `1..7` 映射为 前/后/左/右/上/下/iso，而 03 §2.3 与本 WP 是 前/上/右/等轴测/后/左/下。**建议 Lead 让 G3 采用 03 顺序**（或 G3 只保留 HUD，键位统一交给 `CommandLayer`）。G2 侧无需改。
2. **G1 临时 id 的重复来源**：`layout/shellCommands.ts` 的 `menu.*`/`view.isometric`/`model.surface`/`deliver.export` 与 G2 真实 id 不同，已由 `commands/shellBus.ts#SHELL_COMMAND_ALIASES` 全量映射（`menu.new/cut/copy/paste/selectAll/model.sketch` 无实现 → 菜单显示「不在 G2 命令目录中（未实现）」，不假成功）。建议 G7 把 G1 目录直接替换为 `registry.list()` + `menu.ts`（已提供），可删掉这份过渡目录。
3. **i18n 词典合并**：G0 `i18n` 冻结，本 WP 的 `cmd.*` 词条在 `commands/messages.ts`（zh/en 全量镜像，编译期强制）。建议 G7 把该表并入 `i18n/zh-CN.ts`+`en.ts`，然后删除 `messages.ts` 的本地表——解析顺序不变（本地表 → `t()`），无需改调用点。
4. **浮层状态双源**：G1 `uiStore.commandPaletteOpen` 与本 WP `overlays.ts` 各自存在；`CommandBus` 的 `command.palette.open` 已能打开面板，若 Lead 希望 G1 持有“是否打开”的状态，可让 `uiStore.setCommandPaletteOpen` 调用 `openPalette/closePalette`（G1 写域，一行）；不建议双向绑定。
5. **`view.iso` 命名**：命令 id 用 `view.iso`（与 G3 `StandardView` 一致），标题仍用 G0 既有 `view.isometric`（“等轴测”）；G1 目录的 `view.isometric` 已走别名。
6. **全屏命令**：`view.fullscreen` 是真实浏览器 `requestFullscreen`；jsdom/受限 webview 无此 API 时只 toast「当前环境不允许全屏」，不伪造成功。`⌘⌃F`/`F11` 属保留键，不绑定。

---

## 12. 已知限制 / 风险

1. **未做真实浏览器视觉验收**（浮层模糊、键盘交互在 jsdom 只验证语义）：面板/帮助的视觉与 Esc 焦点归还需 G7 截图阶段目检。
2. **`⌥` 按住显示全部快捷键角标**（03 §2.3 教学装置）未实现——属 P1 打磨，本轮不做；帮助面板已承担教学职能。
3. **`⌘K` 在输入框内可开面板**是刻意贴近 macOS；若 G7 发现与编辑器冲突可把 `allowInTextEntry` 关掉（`keys.ts` 一处）。
4. **G3 视图键位顺序冲突**（§11.3-1）未在本 WP 修改（禁改 G3 写域），只登记。
5. **剪贴板**：`navigator.clipboard` 不可用时显示文本而非谎报“已复制”（有测试路径）。
6. **`view.fullscreen`/`file.open`** 依赖真实浏览器交互（文件选择框、全屏权限），自动化只验证状态与无异常路径。
7. **上下文命令的面 ID 可能过期**：跨步切换后 `selectedFaceIds` 若不在当前快照，命令解析为 disabled + 「选中面的元数据不在当前快照（面 ID 可能已过期）」，不猜。

---

## 13. 复跑命令（逐条可复制）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

# ① 类型
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit

# ② 全量单测（期望 63 files / 518 passed）
node "$PNPM" --dir apps/workbench-ui exec vitest run

# ③ 仅本 WP 的 11 个测试文件（期望 80 passed）
node "$PNPM" --dir apps/workbench-ui exec vitest run \
  src/commands src/shortcuts src/features/line-editor

# ④ 目录统计（复现 logs/catalog-stats.log）
grep -c '    id: "' apps/workbench-ui/src/commands/catalog.ts

# ⑤ 依赖/产物未动（期望全部为空）
git diff --stat apps/workbench-ui/package.json apps/workbench-ui/pnpm-lock.yaml
git status --porcelain apps/workbench-ui/dist apps/workbench-ui/prebuilt.integrity.sha256

# ⑥ 设计纪律（期望 0 / 0）
grep -rnE "#[0-9a-fA-F]{3,8}" apps/workbench-ui/src/commands apps/workbench-ui/src/features/line-editor | wc -l
grep -rn "http://\|https://" apps/workbench-ui/src/commands apps/workbench-ui/src/features/line-editor | wc -l
```
