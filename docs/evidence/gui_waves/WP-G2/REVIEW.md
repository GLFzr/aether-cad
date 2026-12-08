# WP-G2 · 命令层 / 快捷键 / 命令行 — 独立审查报告（REVIEW）

| 项 | 值 |
|---|---|
| 审查对象 | WP-G2 交付物：`apps/workbench-ui/src/commands/**`（17 源 + 7 测试）、`src/shortcuts/**`（2 + 2）、`src/features/line-editor/**`（2 + 2）= **32 文件**；报告 `docs/evidence/gui_waves/WP-G2/REPORT.md` 与 `logs/**` **仅作线索**，不当证据 |
| 审查者 | `rev-g2`（未参与实现；无记忆复核：结论只来自本机实测 + 当前工作树源码） |
| 日期 | 2026-12-09（实测窗口 00:26–00:55 Asia/Shanghai） |
| 基线 | `master@fb806e1`「Phase 17 - macOS design language + industrial CAD workbench（G0-G6 + integration）」（2026-12-09 00:25:10 +0800）。G2 的 32 个文件全部在该 commit 中**新增**；`src/` 自 commit 后无未提交改动（实测期间仅有 `docs/**` 日志被并行波次改写） |
| 实测环境 | Windows 11 + MSYS bash；node v24.21.0（runtimes 内置）；pnpm 11.28.5 via `pnpm.mjs`；vitest 2.1.9；`apps/workbench-ui` 既有 tsconfig（strict） |
| 需求来源 | `docs/GUI_OVERHAUL_PLAN.md` §4、§5.1、§7 G-5/G-7；`docs/evidence/gui_research/03_industrial_cad_ux_patterns.md` §2；`05_kernel_capability_matrix.md` §3.3/§3.8/§6.2；G0 契约 + G1 `layout/commandBus.ts`/`shellCommands.ts` |
| 交付物 | 本文件（审查期间**只写**本文件，未改代码、未 commit） |
| 未做 | 未跑浏览器/截图（本机仅 headless 单测）；未跑 `vite build`/`cargo`（属 G7）；「集成态可用条数」为按宿主注册集做**静态解析推导**，已标注口径 |

---

## ① 判定

**有条件通过（Conditionally Trustworthy）**。

> **复审状态（整改提交 `4b1a552`，2026-12-09 01:02）**：P0-1（上下文命令假 live）、P1-1（S 死键）**已关闭**；P1-2（G3/G2 单键双表）**仅改元数据、运行时 matcher 未变，仍开放**；P1-3（菜单徽标）**部分关闭**（W 已删，`⌘⇧P`/`⌘⇧D` 残留）。逐条证据、剩余项与复审判定见 **§⑧**；§①–§⑦ 保留交付态原判不改写。**最终复审（`479bb83`，2026-12-09 01:37）见 §⑨：P1-2 已在运行时入口修复、可判关闭（2 处 HUD/右键文案残留降 P2）；P1-3 仍未关闭（该 commit 未改 `layout/shellCommands.ts`）。** **终审 `d20954c`（§⑩）：P0/P1 全部关闭，G2 可判 FREEZE（仅剩 P2 记账与 G7 门禁重跑在途）。**

架构与纪律层面质量高、可独立复现：`tsc --noEmit` 0 错；G2 定向 **11 文件 / 80 用例**全绿；全仓 **64 文件 / 522 用例**全绿；86 条目录、42 条 keymap（41 命令）、29 算子 + 4 拒绝、17 条 shell 别名、6 个未知 shell id 的"未实现"原因等均可逐条核对；三态门（live/pending/disabled）在 `registry.dispatch()` 单点收口且测试真断言"pending 不执行"；DSL 模板逐条对照 `crates/aether-lang/src/evaluator.rs` 属实（含对 05 报告 `nurbs_patch` 参数简写的正确纠偏）；零新依赖、零硬编码 hex、零外链、`cadStore/backendClient` 未被本波改动、无删测试。

但存在 **1 个 P0 级诚实性缺陷**和 **3 个 P1 级通道不一致**，P0 关闭前 G-5/G-7 不能判绿：

- **P0-1（假 live）**：⌘K 面板"上下文"组由 `getContextCommands()` 现场生成，但**从未注册进 registry**；`context.face.metrics` / `context.faces.centroidDistance` 在面板里显示 `live`，回车/点击却走 `dispatch(id)` → `{outcome:"missing"}`，**无 toast、无行内提示、面板不关、源码不动**——静默失败，正是本任务"未知 id 不得静默失败"要防的形态。
- **P1-1（帮助宣传死键）**：帮助面板与 `keys.ts` 头注释、REPORT §5.2 都写"S = 命令面板"，但 42 条绑定里**没有 `s`**；`keys.test.ts` 甚至断言 `getBindingForChord("s") === null`（注释仍写 S=palette）——自相矛盾且直接违反"帮助面板不宣传死键"。
- **P1-2（双单键通道语义冲突）**：G3 `viewportCommands` 在视口聚焦时自消化 `1..7/P/X/W/V/F`（`1..7` 顺序为 前/后/左/右/上/下/iso，`P`=投影），G2 keymap 为 03 §2.3 的 前/上/右/等轴测/后/左/下，`P`=阵列；同一键在"视口聚焦/不聚焦"下触发**不同命令**。REPORT §11.3-1 只登记了顺序差异、未登记 `P`，且集成波次未解决。
- **P1-3（菜单徽标 vs 帮助/KEYMAP 双源）**：菜单条徽标读 G1 `shellCommands.defaultKeys`（`⌘⇧P`=参数、`⌘⇧D`=诊断、`W`=线框），帮助/实际绑定读 G2 `KEYMAP`（`⌘⇧P`=设计表、`⌘⇧D` 未绑、`W`=循环显示样式）；按菜单提示按 `⌘⇧P` 得到"设计表待接线"。

### 判定条件（关闭后才算"可信"）

| # | 条件 | 对应问题 | 关闭节点 |
|---|---|---|---|
| C1 | 上下文命令可执行：面板打开/执行前把 `getContextCommands()` 结果注册进 registry（或在执行路径按 Command 对象分派），并给 `dispatch` 的 `missing` 补可见原因；补"选中面 → ⌘K → 上下文项 → 实际执行"的测试 | P0-1 | 本轮收口前（G7 前） |
| C2 | `S` 二选一：真正绑定为命令面板同义键（并补 test），或删掉 `keys.ts` 头注释/`cmd.help.conflicts.s`/REPORT §5.2 中的 S=palette 宣传 | P1-1 | 本轮收口前 |
| C3 | Lead 裁决 G3/G2 单键归属（推荐：G3 只保留 HUD/右键，单键统一走 `CommandLayer`；或至少对齐 `1..7` 并处理 `P`），并把菜单徽标改为 registry 的 `primaryChord`（G1 过渡目录退场） | P1-2 / P1-3 | G7 验收前 |
| C4 | 修正 REPORT 的口径与数字（P2-2/P2-3 清单），避免 G-5/G-7 复核引用"21 条别名 / 空工作区 20 live / 全规格"等失准表述 | P2 | G7 验收前 |

> **P0-1 未关闭前：WP-G2 不得标 FREEZE；G-5（逐项可点且行为一致）与 G-7（无新增假按钮）不得标绿。**

---

## ② 实测摘要（本机重跑，不采信作者日志）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
node "$PNPM" --dir apps/workbench-ui exec vitest run src/commands src/shortcuts src/features/line-editor
node "$PNPM" --dir apps/workbench-ui exec vitest run
```

| 命令 | 实测（本机，2026-12-09 00:26–00:28） | REPORT 声称 | 结论 |
|---|---|---|---|
| `tsc --noEmit` | **exit 0，0 行输出**（首次经管道时重定向复核：`TSC_EXIT=0`，日志 0 行） | 0 错 | ✅ 一致 |
| G2 定向 vitest | **11 files / 80 tests passed**，3.83 s | 11 / 80 | ✅ 完全一致 |
| 全仓 vitest | **64 files / 522 tests passed**，9.41 s | 63 / 518（作者时点） | ✅ 全绿；+1 文件/+4 条 = 集成波次新增 `src/integration/integration.test.tsx`（4 条），G2 自身 80 条不变 |

### 规模与文件数（本机 `wc -l` / `grep it(`）

| 项 | 实测 | REPORT | 差 |
|---|---|---|---|
| 文件数 | **32**（21 源 + 11 测试；commands 17+7、shortcuts 2+2、line-editor 2+2） | 32（§1.1 却写"commands 18 源 + 7 测试"） | 源文件计数口径错 1（17 非 18） |
| 产品代码 | **6,520 行**（`commands` 5,227 + `shortcuts` 729 + `line-editor` 564） | 6,520 | ✅ |
| 测试代码 | **1,439 行**（wc 合计） | 1,437 | −2 行漂移，可忽略 |
| 测试条数 | **80**（`it(` 计数 14/9/12/7/2/3/5/7/7/8/6，与 vitest 输出双证） | 80 | ✅ |
| 目录条数 | **86**（`catalogStatistics`；`id:` 文本 90 = 86 + 4 个上下文命令） | 86 | ✅（§13 复现命令给错，见 P2） |
| keymap | **42 条绑定 / 41 命令 / 14 保留键** | 42 / 41 / 14 | ✅ |
| DSL 表 | **29 算子 + 6 别名 + 4 拒绝**（与 `evaluator.rs` match 臂一致） | 29 / 6 / 4 | ✅ |

### 纪律核查（本机 grep / git，非作者日志）

| 检查 | 结果 |
|---|---|
| 新增依赖 / `package.json` / lock | `git diff cb37530 fb806e1 -- apps/workbench-ui/package.json apps/workbench-ui/pnpm-lock.yaml` **为空**；G2 产品代码 import 仅 react/react-dom/lucide-react + 内部模块（测试另用既有 @testing-library/vitest） ✅ |
| G2 源码硬编码 hex / 外链 | `#xxx` **0**；`http(s)://` **0** ✅ |
| G2 写域外的改动 | 相对基线，G2 三个目录内 **32 新文件、0 修改**；`store/cadStore.ts`、`api/backendClient.ts` 在 Phase-17 commit 中 **diff 为空** ✅ |
| 删测试 | `git diff --diff-filter=D cb37530 fb806e1 -- apps/workbench-ui` 仅有 `dist` 旧资产（集成重建） ✅ |
| dist / 清单 | 由集成波次重建（允许）；G2 自身未触碰（`logs/quality-greps.log` §1 为空，且 G2 目录 0 引用 dist） ✅ |
| 临时文件 | 工作树 `src/**` 干净（仅 `docs/**` 并行日志变动） ✅ |

---

## ③ 七维度结论与证据

### 维度 1 · 诚实性（重点）— **有条件通过**（1×P0 + 1×P1 + 3×P2）

**成立部分（逐条核对）：**

1. **三态门单点收口、不可绕过**：`resolveState` 每次实时求值（`commands/registry.ts:170-223`），`dispatch` 对 pending/disabled **先返回后执行**（`registry.ts:305-334`），`execute` 不可达；注册期强制 `enabled=false⇒disabledReasonKey`、`requires⇒pendingReason`、`available⇒unavailableReason`、`requires[].isAvailable` 必须是函数（`registry.ts:72-98`）。测试真断言"pending/disabled 不调用 execute、源码不变"（`registry.test.ts:137-177`、`catalog.test.tsx:142-154`）。
2. **86 条 pending/disabled 均带真实原因且可翻译**：27 个 pending/unavailable/disabled 文案 key 全部存在于 G2 词典或 G0 i18n（本机脚本核对：missing 0）；文案是具体依赖（G3 视口 / G4 历史 / G5 检查器 / G6 MCP / 上下文原因），非"暂不可用"套话（`commands/messages.ts:54-87`、`131-160`、`189-198`）。
3. **4 个显式拒绝算子没有做成按钮**：`sheetmetal_flange/route_tube_ybc/unfold_dxf/export_stp` 只存在于 `dsl.ts` 拒绝表（`dsl.ts:346-367`）；catalog/palette/keys/line-editor 中 0 处引用（本机 grep 0）；命令行输入拒绝项时给后端原因 + 替代方案，且**不写源码**（`dsl.ts:554-557,604-607`）。
4. **DSL 模板与真实签名一致（抽查 10+，逐字段核对 `evaluator.rs`）**：

| 模板（`commands/dsl.ts`） | 实测真实签名（`crates/aether-lang/src/evaluator.rs`） | 结论 |
|---|---|---|
| `box(dx=100mm,dy=80mm,dz=50mm)` (:56-61) | `:2587-2593` dx/dy/dz default 100/80/50 | ✅ |
| `extrude(distance=50mm,width=100mm,depth=80mm)` (:63-70) | `:2594-2614` sketch=""/distance/draft/origin/normal/width/depth | ✅ |
| `drill_hole(center,diameter,depth,axis)` (:211-218) | `:2831-2836` + `:1365-1388` center/diameter|radius/depth/axis；thread 非空显式 Err | ✅（模板未写 thread） |
| `counterbore(center,cbore_diam,cbore_depth,bore_diam,bore_depth)` (:220-229) | `:2837-2855` 同参数名，负零校验 | ✅ |
| `pattern_circular(count,pcd,hole_diam,center,depth)` (:231-239) | `:2856-2882` count≤32/pcd/hole_diam×0.5/center/depth | ✅ |
| `linear_pattern(count_x,count_y,spacing_x,spacing_y,hole_diam,origin,depth)` (:241-250) | `:2883-2908` 同参数名，count≤16 | ✅ |
| `mirror(plane_origin,plane_normal)` (:252-259) | `:2909-2915` 同参数名 | ✅ |
| `fillet(target=edges(...),radius=2mm)` (:297-304) | `:2977-3002` `get_selector("target")` + radius>0；体积/半径不变量 | ✅（选择器语法见 `parser.rs:944-1051`，`convex&&axis_max(+Z)` 合法） |
| `shell(open_faces=faces(normal ~ +Z),thickness=2mm)` (:315-323) | `:3013-3019` `open_faces` + thickness>0；`normal ~ +Z` 见 `parser.rs:966-980` | ✅ |
| `gear(module=2mm,teeth=20,width=10mm)` (:149-158) | `:2713-2733` module/teeth(整数)/pressure_angle(_deg)/width/bore/profile_shift/backlash | ✅ |
| `nurbs_patch(points,nu,nv,degree_*,knots_*,weights,thickness)` (:127-136) | `:1154-1180` `points/nu/nv` **必填** + `:2695-2701` thickness；**05 报告 "control_net" 是简写**，G2 按源码修正 | ✅（纠偏正确，REPORT §0.4/§7 已申报） |
| `thread(diameter,pitch,length,hand)` / `helix(...)` / `loft_g3(...)` | `:2761-2783` / `:2734-2760` / `:3027-3047` | ✅ |

> 同时核对上游语义：`needsUpstream` 与 `cur_handle.ok_or` 一致（boolean_*/drill_hole/counterbore/pattern_*/mirror/translate/rotate/scale/rib/fillet/chamfer/shell=true；box/extrude/revolve/sweep/cylinder/sphere/cone/torus/nurbs*/gear/helix/thread/loft=false），且"基本体/扫掠/NURBS/齿轮/螺旋/螺纹/loft 不 `|> base`"的插入策略与 `evaluator.rs:188` 的消费语义一致（`dsl.ts:687-713,549-585`）。单位一律 mm、`rotate` 90 为度（`evaluator.rs:2941-2943` 错误文案明示 degrees）。

5. **mock/离线路径不谎报**：`cmd.line.insertedMock` 明说"本地模拟数据已重建"（`messages.ts:259`，`LineEditor.tsx:149-151`）；导出 mock 文件带 `MOCK_` 前缀（`providers/aerospaceValveMockProvider.ts:360-380`）；AppBar 有全局 MockDataBadge。

**缺陷：**

- **P0-1（本维度违规）上下文命令假 live 静默失败**：见 ④/⑤。面板把 `getContextCommands()` 的行标成 `live`（`CommandPalette.tsx:274` 用 `resolveState(command对象)`），执行却 `dispatch(id)`（`:139`），而 registry 里没有这些 id → `missing` 且**不通知**（`registry.ts:306-313`）。`catalog.test.tsx:135` 手动 `register(commands)`、`CommandPalette.test.tsx:134-146` 只断言"出现"，两处测试恰好掩盖了缺陷。
- **P1-1（本维度违规）S 死键宣传**：见 ④。
- **P2**：① mock 模式下由**面板/快捷键**触发的建模插入，toast 仍是"已插入…正在求值…"（`commands/apply.ts:85-101` 只区分 error，不区分 `applied.mock`；诚实变体只写在 LineEditor 的手工消息里）；② 命令行"后端语义错误在同一行显示"只在 `backendStatus!=="live"` 的显式同步路径成立（`apply.ts:52-64` 立即返回，live 的 evaluate 是异步的，LineEditor 未订阅 `lastError`），正常 live 下内核拒绝只在状态栏/诊断体现；③ `view.display.cycle` 在宿主缺 `getState` 时从 `"shaded"` 起算（`catalog.ts:230-237`），非谎报但会错档（G3 宿主已实现 `getState`，无实害）。

### 维度 2 · 命令目录与 G1 接线 — **通过**（3×P2）

- **目录真实**：`catalogStatistics()` = 86；分类/分组与 REPORT §2 表一致（`byCategory` view 30/file 3/edit 4/model 28/inspect 10/deliver 8/help 3；`byGroup` view 26/panel 4/…）。三态解析由 store/host 实时决定，不是静态标注（`catalog.ts:81-83,683-713,980-982,1203-1205`）。
- **shellBus 映射完整（对可实现 id）**：`SHELL_COMMAND_ALIASES` **17 条**（REPORT 写 21，见维度 7），目标全部存在（`shellBus.test.ts:59-63`）；实测 G1 菜单 50 个 id 中 **44 个**可解析（15 别名 + 29 同名），**6 个无实现**（`menu.new/menu.cut/menu.copy/menu.paste/menu.selectAll/model.sketch`）→ `canRun` 返回 `"「id」不在 G2 命令目录中（未实现），不会假装执行"`（`shellBus.ts:73-91`，`messages.ts:189`），菜单项 `disabled` + `title` 显示原因（`MenuBar.tsx:95-112`、`components/primitives/Menu.tsx:163,245-249`）。
- **命令区 14 条全部可解析**（2 条走别名：`model.surface→model.nurbs`、`deliver.export→deliver.export.stp`），无"未实现"项。
- **集成态可用性（静态推导，口径见下）**：

| 通道 | 空工作区（G3 引擎就绪 + G7 宿主已注册） | mock 场景载入后 | 依据 |
|---|---|---|---|
| 86 条目录 | **live 55 / pending 11 / disabled 20** | **live 71 / pending 11 / disabled 4** | 宿主注册集 = `WorkbenchRuntime.tsx:109-158`（panels/timeline/commandBar/inspector.openParameterPanel/tree.focus/delivery/diagnostics）+ `WorkbenchViewport.tsx:30-38`（viewport/filter）；**未注册** history/selection/settings/units/mcp/inspector.focusSection/focusFace |
| 菜单 50 条 | **live 28 / pending 6 / disabled 10 / 未实现 6** | live 37 / pending 6 / disabled 1 / 未实现 6 | 同上逐条解析（`deliver.export`→stp 空源 disabled；`inspect.mass/volume/area` 无快照 disabled） |
| 命令区 14 条（G1 渲染列表） | **live 6 / disabled 7 / pending 1** | **live 12 / disabled 1（干涉 library-only）/ pending 1（DFM）** | 同上 |

> 口径说明：宿主注册是确定性的代码事实，但引擎就绪/模型载入属运行时；以上为静态推导，未在浏览器实测。REPORT 的 `20/46/20` 是 **完全不注入 command host** 时的解析结果（=空宿主单测态），不是"空工作区"产品态——见维度 7 P2-2。

- **P2**：① `menu.ts`（69 行，MenuItem/命令区适配）在 `src/**` 中 **0 个 importer**，集成未使用；REPORT §0.1 却称菜单/命令区"通过 shellBus 与 menu.ts 接入"（实际只有 shellBus 生效）。② 集成的 CommandBar 渲染的是 G1 `COMMAND_BAR_COMMANDS`（`shellCommands.ts:273-288`），与 G2 `COMMAND_BAR_IDS`（`catalog.ts:1522-1537`）是**两份不同的 14 条**（G1 有干涉/导出，G2 有适配视图/显示样式）。③ `dispatch` 对 `missing` 不 toast（`registry.ts:306-313`，测试 `registry.test.ts:207-210` 默认接受），只靠入口先 `canRun` 兜住；建议补原因。

### 维度 3 · ⌘K 面板 — **有条件通过**（P0-1 在面板；2×P2）

- **排序**：`search.ts:49-108` 实现的档位与 REPORT §4.2 表逐项一致（精确别名 1000 > id 980 > 标题 960 > 前缀 900/880/860/840/820 > 子串 700 > 模糊 300-500 + 最近/live/pending 加权；平票按 state→标题短→id），有测试（`registry.test.ts:213-240`）。
- **最近使用**：`markRecent` 去重置顶、上限 12、localStorage 持久化（`registry.ts:41-44,262-292`），空查询显示最近≤5（`CommandPalette.tsx:71-76`），测试覆盖（`CommandPalette.test.tsx:118-132`、`registry.test.ts:242-260`）。
- **禁用原因展示**：非 live 行有 `StatusPill` + 原因文本 + `aria-disabled`（`:313-329`）；pending/disabled 执行后**面板保持打开**（`run()` 只在 executed/failed 关闭，`:137-144`；测试 `:86-106`）。
- **键盘**：↑↓/Home/End/Enter/Esc/⌥Enter ✓（`:157-200`）；Tab **只显示参数提示**（`:176-186`），不是 03 §2.4 要求的"补全参数"（P2）。
- **a11y**：`role=dialog`+`aria-modal`，输入 `role=combobox`+`aria-controls`+`aria-autocomplete`+`aria-activedescendant`，列表 `role=listbox`、行 `role=option`+`aria-selected`（`:216-262,277-291`）✅；P2：关闭时未恢复触发器焦点，`aria-expanded` 恒 `true`（仅打开时渲染，无实害）。
- **双源**：`uiStore.commandPaletteOpen/setCommandPaletteOpen`（`store/uiStore.ts:32,45,70,107`）在 `src/**` 中**无任何读写点**（本机 grep），G2 未使用；真实状态唯一源是 `commands/overlays.ts`。**无运行时冲突**，但集成 `WorkbenchRuntime.tsx:16` 的注释声称有"palette open-state bridge to uiStore"，代码中不存在（P2/集成风险）。
- **P0-1**：上下文组 4 条命令显示为 live/disabled/pending，但 `live` 两条执行即 `missing` 静默；这是本维度最大缺陷（同上）。

### 维度 4 · 快捷键引擎 — **有条件通过**（2×P1 + 1×P1 集成 + 3×P2）

- **42 绑定/41 命令/14 保留键**与 REPORT 一致（`keys.ts:359-418,87-102`）；保留键在解析与匹配两处双重拒绝（`keys.ts:454-472`），测试覆盖（`keys.test.ts:64-72`）。
- **typing guard**：input(非文本类型除外)/textarea/select/contenteditable 不劫持，IME/keyCode229/defaultPrevented 忽略；⌘K 例外、Esc 不绑定放行（`useShortcuts.ts:75-106,147-163`）✅；`⌘K` 在浮层内可用（`allowInModal`）、`⌘K` 在输入框可用（`allowInTextEntry`）✅。
- **作用域**：`modal` 抑制除 `allowInModal` 外全部；`line-editor` 聚焦时抑制 `viewport` 域单键（`useShortcuts.ts:134-138`；LineEditor 挂 `useShortcutScope("line-editor", focused)`，`LineEditor.tsx:71`）✅。
- **双执行核查（不通过为"无双执行"）**：G3 的视口键盘是 wrapper 的 React onKeyDown（`Viewport3D.tsx:380-389`，`tabIndex=0 role=application`），匹配后 `preventDefault+stopPropagation`；G2 是 window 冒泡监听。事件先到 React root（stop）再到 window → **不会双执行**（且 G2 还检查 `defaultPrevented`）。REPORT §11.3-1 的"双方不会双执行"属实。
- **P1-1 S 死键**：`keys.ts:14-16` 头注释"2. S = command palette"、`messages.ts:112` 帮助条目、REPORT §5.2 均宣传 S；实际 `KEY_BINDINGS` 无 `s`，`keys.test.ts:87-91` 断言 `getBindingForChord("s")` 为 null 且注释仍写 "S is the command palette" —— 帮助面板直接展示这条假陈述（`help.tsx:183-188`）。违反 03 §2.3（S 是面板同义键）与"帮助不宣传死键"的自我纪律。
- **P1-2 与 G3 的双单键表**：`viewportCommands.ts:196-246` + `matchViewportKey`（`:263-296`）把 `1→front,2→back,3→left,4→right,5→top,6→bottom,7→iso`、`P→projection.toggle`、`G→grid`、`Esc→cancel tool` 作为视口聚焦语义；G2 为 `1→front,2→top,3→right,4→iso,5→back,6→left,7→bottom`（`keys.ts:378-384`）、`P→model.pattern`（`:400`）。结果：同一个 `2/P` 在"视口聚焦/不聚焦"下行为不同；`P` 冲突 REPORT 未登记。REPORT §11.3-1 只登记了顺序差异且称"G2 侧无需改"，集成波次也未处理（当前代码仍是 G3 顺序）。
- **P1-3 菜单徽标双源**：`MenuBar.tsx:103` / `CommandBar.tsx:111` 用 G1 `commandShortcut(command)`（`shellCommands.ts` 的 `defaultKeys`），帮助用 G2 `KEYMAP`。实测冲突：`inspect.parameters` 菜单徽标 `⌘⇧P`（`shellCommands.ts:217`）而 G2 把 `⌘⇧P` 绑给 `inspect.designTable`（`keys.ts:414`）；`deliver.diagnostics` 徽标 `⌘⇧D`（`:248`）在 G2 无绑定；`view.wireframe` 徽标 `W`（`:147`）而 G2 `W`=循环显示样式（`:387`）。
- **P2**：① 03 §2.3 仍有 5 项未实现且 REPORT 只申报了 ⌥ 一项：`S`（实为 P1）、`Z` 窗口缩放、`⌥X` 拖剖切深度、`⌘⇧V` 视图标签菜单、`⌥` 按住显示角标（`REPORT.md:453` 只认领了 ⌥）；② F1 没有 `allowInModal`（`keys.ts:363`），但 `useShortcuts.ts:16` 注释与 REPORT §5.3 写"modal 只允许 ⌘K、F1"——浮层打开时 F1 实际被抑制（行为可接受，文案错）；③ "无任何命令需要两个修饰键"（REPORT §5.2-5、`messages.ts:115`）与 `⇧⌘Z/⌘⇧T/⌘⇧P` 矛盾；④ 单键 `E/⇧E` 为 global 作用域（`keys.ts:415-417`），未按 03 §2.3"视口聚焦时"限定——目前靠 typing guard 兜底，未见实害。

### 维度 5 · 视口命令行 — **有条件通过**（3×P2；主体成立）

- **形态**：22px 单行（`h-control-sm` = `--control-sm:22px`，`styles/tokens.css:195`；质量日志 `quality-greps.log:79-81` 与 `LineEditor.tsx:255` 一致）；行上方消息 `role=alert`（错误红）/`role=status`，行高不跳变（`:236-252`）。
- **输入①模式命令**：6 个模式 → registry id（`parse.ts:35-67`），pending 在行内显示"该命令尚未接线：<原因>"，live 走宿主；测试用宿主 spy 断言真实调用（`LineEditor.test.tsx:68-79`）。
- **输入②DSL 直写**：`identifier(` 识别（`parse.ts:100-111`）→ `planRawStatement`（算子表/拒绝项/括号平衡/上游实体）→ `applySourceEdit`：`setSourceCode` + 条件 `syncWithBackend`（`apply.ts:41-65`）；测试用 mock fetch 断言 `/api/evaluate` 被调用、`sourceCode` 真变、非法算子源码不变（`LineEditor.test.tsx:81-112`）✅。
- **输入③参数追问**：**未实现**。03 §2.5 要求的 `radius?` 追问链（执行后进入补参状态）没有代码；REPORT §6.2 行③把"pending 命令在行内解释原因"当作第三类输入，标题仍叫"参数追问"——措辞易误读为已实现（P2）。`arguments` 只为面板 Tab 提示/未来流程声明（`catalog.ts` 7 条命令）。
- **Tab/历史**：Tab 补全命令/模式值/算子/参数名并可循环（`parse.ts:210-271`、`LineEditor.tsx:156-172`），↑/↓ 50 条历史、Esc 清空（`:174-226`），测试覆盖（`LineEditor.test.tsx:114-139`）✅。
- **P2**：① 计划 §4 写"插到光标处"，实现固定追加 EOF（`dsl.ts:435-440`，`LineEditor` 无 cursor API），且无 03 §2.5 的 1.5s 插入高亮；② 正常 live 下内核语义拒绝不回到命令行同一行（见维度 1 P2②）；③ `parseLine` 不校验参数级语法（如 `box(dx = abc)` 会插入后由内核报错），与 03 §2.5"格式错不发送"只覆盖了括号/算子级；④ `filter` 模式缺 03 的 `feature` 取值（宿主契约也只有 face/edge，属诚实收缩，未申报）。

### 维度 6 · 纪律 — **通过**

- 零新依赖（package/lock 相对基线空 diff；G2 import 仅 react/react-dom/lucide-react/内部）；零 hex、零外链；G2 32 文件全部为新增，无越界修改；`cadStore.ts`/`backendClient.ts` 在整个 Phase-17 commit 中 diff 为空；无删测试；dist/清单只被集成波次重建（任务已声明"不算"）；工作树 `src/**` 干净。唯一可指摘的是 REPORT 对"未触碰"的自我申报无法从单提交历史上逐文件归因（全部 G0–G6 在 `fb806e1` 一个 commit），但 G2 域的 diff 形状（只增不改）与 `quality-greps.log` §4 的记录一致，未发现反证。

### 维度 7 · 报告准确性 — **有条件通过**（1×P1 + 1×P2 组）

**属实的数字**：80/11 测试、21 源/6520 行、86 条、42/41/14 keymap、29+4 DSL、6 模式、命令区 14、20/46/20（**但口径错**，见下）、nurbs 纠偏、tsc/518 快照（作者时点）。

**失准/需修正（P2-2）**：
1. `REPORT.md:49`/§11.3-2 "**21 条** shell id 别名映射" → 实测 **17 条**（`shellBus.ts:37-62`）。
2. `REPORT.md:30` "commands **18 源** + 7 测试" → 实测 **17 源**（总数 21+11 正确）。
3. `REPORT.md:18/77/174` "空工作区 live 20 / pending 46 / disabled 20" → 该数字是**未注入 command host** 的空宿主解析态；集成态空工作区推导为 **55/11/20**（宿主注册后 34 条变 live），mock 场景载入后为 **71/11/4**。表头写"空工作区"会误导读者以为产品里 46 条命令不能点。
4. `REPORT.md:18` "六类齐全" → 实为 **7 个 category / 8 个显示组**（含 context 动态组为 9）。
5. `REPORT.md:481-482` 复现命令 `grep -c '    id: "'` 实测 **80**（只匹配 4 空格缩进的行；全 `id:` 为 90，需减 4 个 context 才是 86）——该配方不能复现 `catalog-stats.log` 的 86。
6. `REPORT.md:6/336/366/473` "63 文件/518 用例" 是作者时点；当前树为 **64/522**（集成新增 `integration.test.tsx` 4 条），复跑期望值需更新。
7. 测试代码 1,437 行 → 实测 **1,439** 行（2 行漂移）。
8. `REPORT.md:21` "⌘K 实现 03 §2.4 **全规格**" 过头：Tab 只是提示不是补参、无"上次中断命令"、无关闭焦点归还（§4.1 的局部表反而准确）。
9. `REPORT.md:441` 集成冲突只登记 G3"顺序不同"，未登记 `P`（投影 vs 阵列）与 `G/Esc`；且称"建议 Lead 让 G3 采用 03 顺序"，集成后当前代码仍是 G3 顺序（冲突未关闭）。
10. `REPORT.md:444` 已申报"浮层状态双源"，但未指出集成 `WorkbenchRuntime.tsx:16` 的"palette bridge"注释与代码不符（实际没有任何桥）。

**P1-1（属报告/实现一致性）**：`REPORT.md:278` 与 `keys.ts` 头注释、帮助文案均写 S=命令面板，但实现无 S 绑定、测试断言 null（见维度 4）。

---

## ④ P0 / P1 / P2

### P0（关闭前不得 FREEZE / 不得把 G-5、G-7 标绿）

- **P0-1 上下文命令显示"可用"但执行静默失败（假 live）**
  - 证据链：`catalog.ts:1397-1499` 定义 4 条 `context.*`（`getContextCommands` 返回值，不在 `CATALOG_COMMANDS:1506-1515` 内）；`CommandPalette.tsx:56-69` 把它们放进分节，`:139` 用 `commandRegistry.dispatch(command.id)` 执行；registry 中无注册点（本机 grep `.register(` 仅 `registry.ts:117,393`）→ `registry.ts:306-313` 返回 `{outcome:"missing"}` 且**不调用 notifyCommand**；面板 `:137-144` 仅在 executed/failed 关闭 → 用户点击/回车后界面无任何反应。
  - 触发条件：视口选中 ≥1 面（`context.face.metrics`/`faces.centroidDistance` 显示 live）或仅 hover（`face.inspect` pending）→ ⌘K → 上下文组 → Enter。
  - 影响：违反 G-7"无新增假按钮"与本任务"未知 id 不得静默失败"；REPORT §2 表 `live*`、§4.4 的"真实快照数据复制/近似质心间距"在交付态**不可达**。
  - 测试掩盖：`catalog.test.tsx:135` 手工 `register(commands)` 后才断言 live；`CommandPalette.test.tsx:134-146` 只断言行存在，未执行。
  - 修复：面板构建/执行前 `register(contextCommands)`（或按对象分派）；`dispatch` 的 `missing` 补可见原因 toast；补"选中面→⌘K→上下文项→真实执行（复制/通知）"测试。

### P1

- **P1-1 S 被帮助面板宣传为命令面板，但无绑定**：`keys.ts:14-16`（注释）、`:359-418`（无 `s`）、`keys.test.ts:87-91`（断言 null、注释写 S=palette）、`messages.ts:112`、`help.tsx:183-188`（渲染该条）、`REPORT.md:278`、03 §2.3 明确"`S` 也做成命令面板同义键"。用户按 S 无反应；帮助面板展示假陈述。修复：绑定 `s`（建议与 B 一致，`openPalette()`）或删宣传并改测试/报告。
- **P1-2 G3/G2 单键双表：数字顺序全部不同 + `P` 冲突（集成未解决）**：`viewportCommands.ts:196-246`（1前/2后/3左/4右/5上/6下/7iso、P=投影、G=网格、Esc=取消工具）vs `keys.ts:378-384,400`（1前/2上/3右/4等轴测/5后/6左/7下、P=阵列）；`Viewport3D.tsx:380-389` 视口聚焦时 stopPropagation。无双执行（已核），但同一键行为随焦点漂移；`P` 冲突未在 REPORT 登记。
- **P1-3 菜单徽标与帮助/真实绑定不一致**：`shellCommands.ts:147,217,248`（W/⌘⇧P/⌘⇧D）→ `MenuBar.tsx:103`、`CommandBar.tsx:111` 渲染；`keys.ts:387,414`（W=cycle、⌘⇧P=designTable；⌘⇧D 未绑）；帮助读 KEYMAP。按菜单提示操作会得到另一条命令（`⌘⇧P` → "设计表待接线"）。建议菜单徽标改读 registry `primaryChord`（或启用 `menu.ts`），并删 G1 `defaultKeys`。

### P2（建议，不阻塞本轮，但应进 G7 清单）

- **P2-1** `dispatch` 对 `missing` 不通知（`registry.ts:306-313`）；shellBus `run` 对未实现 id 因此也是静默（`shellBus.ts:96-98`），目前仅靠入口 `canRun` 禁用兜底。
- **P2-2** 报告数字/口径 9 处（见维度 7 列表）。
- **P2-3** ⌘K"全规格"过头：Tab 仅提示（`CommandPalette.tsx:176-186`）、无"上次中断命令"（`:71-84`）、关闭无焦点归还（`:133-135`）。
- **P2-4** 命令行未实现 03 §2.5 参数追问链；未按计划 §4"插到光标处"（`dsl.ts:435-440` 追加 EOF），无 1.5s 高亮；live 内核语义错误不回流到行内（`apply.ts:52-64`）。
- **P2-5** 在面板内选择 `model.boolean`/`model.pattern` 会先 `openPalette("bool"|"pattern")` 再被 `run()` 的 executed 关闭（`catalog.ts:724,814` + `CommandPalette.tsx:137-143`）→ 子面板流程变成死路（快捷键/命令区触发则正常）。
- **P2-6** mock 下经面板/快捷键插入时 toast 仍是"正在求值…"（`apply.ts:91-101` 不区分 `applied.mock`；`LineEditor.tsx:149-151` 才有诚实变体）。
- **P2-7** `menu.ts` 0 importer（死代码）；集成菜单仍是 G1 过渡目录——86 条目录中只有 **41 条**能由 50 个菜单条目触达（多 id 折叠到同一命令），其余 45 条只出现在 ⌘K/帮助/命令行；G2 `COMMAND_BAR_IDS` 与渲染的 G1 `COMMAND_BAR_COMMANDS` 是两份不同列表。
- **P2-8** F1 未标 `allowInModal`（`keys.ts:363`）与 `useShortcuts.ts:16`/REPORT §5.3 文案不符（行为无实害）；03 §2.3 的 Z/⌥X/⌘⇧V/⌥ 未实现且报告未逐项申报（只申报 ⌥）。
- **P2-9** `uiStore.commandPaletteOpen` 为死状态，`WorkbenchRuntime.tsx:16` 注释声称有桥接（实际无）；无害但应删注释或实现单向桥。
- **P2-10** a11y 细节：面板非 G0 `Dialog`、无焦点 trap/归还；`aria-expanded` 恒 true；`aria-disabled` 行仍可点击（产品决定，建议注释说明）。

---

## ⑤ 集成风险（跨 WP，非 G2 写域，供 Lead 裁决）

1. **G4/G5/G6 的命令宿主只注册了一部分**：`WorkbenchRuntime.tsx:109-158` 注册 panels/timeline/commandBar/inspector.openParameterPanel/tree.focus/delivery/diagnostics，`WorkbenchViewport.tsx:30-38` 注册 viewport/filter；**未注册** history、selection、settings、units、mcp、inspector.focusSection/focusFace。因此集成态仍有 **11 条 pending**：`view.units.mm/in`、`settings.preferences`、`edit.undo/redo`、`edit.deleteFeature`、`edit.rollback`、`inspect.material/tolerance`、`inspect.dfm`、`inspect.designTable`。其中 `edit.undo/redo/deleteFeature/rollback` 在 `src/**` 中**完全没有任何实现**（本机 grep 0 处 `canUndo/undo()/deleteSelectedFeature/rollbackToSelectedStep` 的产品实现）——03 §7.5/计划 §5.1 #4 的文本事务历史层目前**无 owner**，且 `⌘Z` 在输入框外只会弹"历史层 G4 接线后可用"。建议 G7 前明确 owner 或降级文档口径（G2 的 pending 声明本身是诚实的）。
2. **G3 单键表与 G2 重叠**：见 P1-2；建议 Lead 让 G3 把单键统一交给 `CommandLayer`（G3 保留 HUD/右键与 `Esc`），或至少统一 `1..7` 并去掉 `P/G` 冲突；否则"视口聚焦时按 2/P"与文档/快捷键表不一致。REPORT 已登记但集成未采纳，需在 G7 收口时决策。
3. **菜单/命令区的命令来源仍是 G1 过渡目录**：`layout/shellCommands.ts` 的 `defaultKeys` 与 6 个无实现 id 造成 P1-3 的徽标冲突与 6 个死菜单项。G2 已交付 `menu.ts` 适配器，建议 G7 把菜单切到 `registry.list()` + `menu.ts`，一次消除"50 条 vs 86 条"和徽标双源。
4. **About 入口双源**：AppBar"关于"走 G1 toast（`AppBar.tsx` more 菜单），G2 `AboutDialog` 只能从 ⌘K/help.about 打开；两处文案不一致。G2 报告未列，建议 G7 统一到 G2 命令。
5. **验证覆盖缺口**：`integration.test.tsx` 只验证"⌘K 打开真面板"和宿主注册，未覆盖上下文命令执行、菜单徽标一致性、G3/G2 单键一致性；P0-1/P1-2/P1-3 均因此逃过集成测试。
6. **dist/验收**：当前 `dist`/`prebuilt.integrity.sha256` 由集成波次重建（允许）；P0/P1 修复后需按 G7 pipeline 重建并重跑离线门禁，否则 G-2/G-3 证据与源码不一致。

---

## ⑥ 结论

WP-G2 的**架构底座可信**：单一 registry + 三态诚实门 + 单执行链 + 三入口（菜单/命令区/⌘K/命令行/快捷键）全部走 `dispatch`；目录、keymap、DSL 表、i18n、mock/离线文案的诚实性大体到位；工程纪律（类型、测试、零依赖、零外链、写域、不删测试）实测通过；DSL 模板逐条与求值器一致，是本波最扎实的部分。

**但"无假按钮"这一核心卖点在交付态有 1 个 P0 破口**：⌘K 上下文组的 live 命令点击后静默无反应（未注册 + missing 不提示），且被两处测试恰好掩盖；另有 3 个 P1 属"帮助/菜单宣传与真实绑定不一致"（S 死键、G3 单键顺序与 P 冲突、菜单徽标 ⌘⇧P/⌘⇧D/W）。这些不推翻整体设计，但**必须在 G7 收口前关闭 P0-1 与 P1-1，并对 P1-2/P1-3 做出 Lead 裁决**；报告需按维度 7 修正口径，否则 G-5/G-7 的"逐项可点且行为与说明一致"不成立。

**判定：有条件通过**（C1–C4 关闭后视为通过；P0-1 未关闭则视为不通过）。

---

## ⑧ 复审记录（整改提交 `4b1a552` · 2026-12-09 01:03–01:15 实测）

> 应 Lead 整改请求的**追加复审**；§①–§⑦ 保留交付态原判不改写。复审基线：`master@4b1a552`（2026-12-09 01:02:25，`git status -- apps/workbench-ui/src` 为空）。该 commit 同时含 G3/G4 文件（非 G2 写域），本节只对 G2 相关项负责。

### ⑧.1 实测（本机复跑）

| 命令 | 实测 |
|---|---|
| `tsc --noEmit` | **exit 0，0 行输出**（重定向复核） |
| G2 定向 `vitest run src/commands src/shortcuts src/features/line-editor` | **11 文件 / 81 用例 passed**，3.43 s（80 + 新增 1 条，与 Lead 声称一致） |
| 全仓 `vitest run` | **64 文件 / 526 用例 passed**，7.29 s（与 Lead 声称一致） |
| 变更范围 `git diff fb806e1 4b1a552 -- apps/workbench-ui/src` | 13 文件：G2 相关 7（`CommandPalette.tsx` +13、`CommandPalette.test.tsx` +17、`keys.ts` +2、`keys.test.ts` 1/1、`layout/shellCommands.ts` 1/1、`features/viewport/viewportCommands.ts` 7/7、`viewportCommands.test.ts` 3/1）；其余 tree/timeline 属 G4 波次 |
| 删测试 | 0（`--diff-filter=D` 为空） |

### ⑧.2 P0 / P1 逐条关闭状态（编号沿用 §④）

| 项 | 状态 | 依据与残余 |
|---|---|---|
| **P0-1** 上下文命令假 live / 静默失败 | **关闭** | `CommandPalette.tsx:143-151` 在 dispatch 前按当前 `selectedFaceIds/hoveredFaceId` 注册 `getContextCommands()`，随后 `dispatch(id)` 必命中；`CommandPalette.test.tsx:148-163` 断言点击后 `context.face.metrics` 已注册（旧代码会超时失败）。live 路径（metrics/centroidDistance 基于 selectedFaceIds，浮层期间选择不变）现可真实执行或在 disabled/pending 时给出原因。**残余 P2**：① `dispatch` 的 `missing` 仍不提示（`registry.ts:306-313`）；② 新测试只断言"注册"，未断言"执行"——且 fixture `selectedFaceIds:[1]` 与 mock 快照真实 face_id（step0=2、step1=7）不符、默认 `activeStepIndex=3` 的 `faces=[]`，"runs" 实际走 disabled 警告分支，测试名强于断言（建议改用真实 face_id + 断言 toast/剪贴板）；③ hover-only `context.face.inspect` 在"渲染后生成集合变化"的极端时序下仍可能 missing（行会随 hover 清空重渲染，实际概率低） |
| **P1-1** S 死键 | **关闭** | `keys.ts:362-364` 新增 `s→help.palette`；`keys.test.ts:91` 改为断言 `help.palette`；`messages.ts:112` 的"S = 命令面板"现为真；keys.ts 头注释/帮助文案/03 §2.3 三者一致。`assertKeymapValid` 通过、无 chord 冲突；G3 不消费 `s`、无双执行；输入框 typing guard 不劫持。**残余 P3 记帐**：`REPORT.md:22/§5.1` 仍写 42 条且全局表未列 S、`logs/catalog-stats.log` 仍 42；实际 **43 绑定 / 41 命令**（本机计数） |
| **P1-2** G3/G2 单键双表 | **未关闭（仅改元数据，运行时未变）** | descriptor 已对齐 03：`viewportCommands.ts:198-237`（1 front/2 top/3 right/4 iso/5 back/6 left/7 bottom）、`:233` projection 标 `"Shift+P"`；`viewportCommands.test.ts:120-124` 只断言 descriptor keys。**但真正的键盘入口 `matchViewportKey`（`viewportCommands.ts:277-312`）未改**：仍 `2→view.back`、`4→view.right`、`7→view.iso`（`:283-296`），`case "p"` 不判 `shiftKey` 直接 `projection.toggle`（`:305-306`）；`Viewport3D.tsx:382` 用它处理视口聚焦键盘。故视口聚焦时数字仍是旧序、P 仍被 G3 `preventDefault+stopPropagation`（`Viewport3D.tsx:384-385`）吞掉 → **G2 `model.pattern`（P）在视口聚焦时仍不可触发，P1-2 的核心冲突原样保留**。且新增矛盾：表/测试说 iso=4，matcher/旧断言仍 7（`viewportCommands.test.ts:36` 仍断言 `7→view.iso`）；HUD/右键/注释仍标 "(P)"（`ViewportHUD.tsx:164,337-338`、`viewportCommands.ts:356`、`:275` 注释）——属"测试绿但行为未变"。修复建议：matcher 从 `viewportCommands[].keys` 派生或同步改 switch；`p` 按 `shiftKey` 区分（plain P 返回 `null` 交还 G2，Shift+P 才 projection）；补 `matchViewportKey` 行为断言（2=top/7=bottom/plain P=null/Shift+P=projection）；同步 HUD/右键/注释 |
| **P1-3** 菜单徽标双源 | **部分关闭（1/3）** | W 徽标已删（`shellCommands.ts:147`，view.wireframe 无 defaultKeys）✅；仍残留：**`inspect.parameters` 徽标 `⌘⇧P`**（`shellCommands.ts:217`）与 G2 `inspect.designTable` 的 `mod+shift+p`（`keys.ts:414`）冲突 → 按菜单提示得到"设计表待接线"；**`deliver.diagnostics` 徽标 `⌘⇧D`**（`shellCommands.ts:248`）在 G2 无任何绑定（该命令已 live，徽标是死键）。另 4 个未实现菜单项（menu.cut/copy/paste/selectAll）仍带 `Mod+X/C/V/A` 徽标（P2：disabled+原因已显示）。建议最小修复：删这两条 `defaultKeys`（G1 写域），或 MENU 徽标统一改读 registry `primaryChord`（G7 换源） |

> **另记口径偏差（不阻塞）**：Lead 消息称"`ViewportHostApi` 增加 zoomIn/zoomOut"，但 `hostAdapter.ts:69-71,117-118` 与 `hostContract.test.ts:46-47` 在 `fb806e1` 即已存在，本 commit 对这两个文件 **无 diff**；集成态 `view.zoomIn/Out` 原本即 live（见 §③维度 2），无需返工，但整改说明需与事实对齐。

### ⑧.3 其它复核（应 Lead 提问逐条回答）

1. **「是否还有其它 `context.*` 路径可静默 missing」**：没有第二处"显示但未注册"通道——`getContextCommands` 仅被 `CommandPalette` 使用（本机 grep）；帮助/命令行/菜单/shellBus 均从已注册 registry 取命令。残余只有 `dispatch(missing)` 本身不 toast 这一个通用口子（P2-1）。
2. **「S 键是否与帮助/文档一致」**：一致（`keys.ts:364` 绑定、`keys.test.ts:91` 断言、`messages.ts:112` 帮助条目、keys.ts 头注释）。`⇧S` 仍为抽壳；`KEYMAP` 现 43 条/41 命令；`s` 与 `mod+s` 规范化后不同 chord，无冲突。
3. **「1..7 与 P/Shift+P 是否与 03 §2.3 一致且无双执行」**：**元数据一致，行为不一致**。`viewportCommands` 表已按 03 改，但 `matchViewportKey`（唯一运行时消费者）仍是旧序且 plain P 仍投影（见 P1-2）。**无双执行仍成立**（G3 聚焦时 `stopPropagation`，G2 为 window 冒泡监听；未聚焦时 G3 不参与），但"视口聚焦/不聚焦"数字与 P 的行为漂移依旧。
4. **「菜单徽标是否还残留其它不一致」**：本机脚本对 29 个带 `defaultKeys` 的菜单项逐条对比 G2 `KEYMAP`（按 alias 解析目标 id）：除上表 2 个真冲突 + 4 个 disabled 未实现项外，其余全部一致；W 冲突已消。
5. **回归与纪律**：无删测试；`apps/workbench-ui/src` 工作树干净（本次复审不改代码、不 commit）；dist/清单随 commit 重建（允许）。

### ⑧.4 剩余项（P2 / 待办，按优先级）

1. **P1-2 行为修复**（最高优先）：matcher 与 descriptor 同步；plain P 交还 G2；HUD/右键/注释改 Shift+P；补 `matchViewportKey` 行为测试（含 plain P=null）。
2. **P1-3 残留**：删除 `inspect.parameters`/`deliver.diagnostics` 的 G1 `defaultKeys`（或改读 registry）；menu.cut/copy/paste/selectAll 的 native 徽标随 G7 菜单换源一并处理。
3. `dispatch(missing)` 补可见原因 toast（`registry.ts:306-313`）；上下文注册可加"注册被点击对象"双保险，避免生成集合漂移。
4. 强化 P0 回归测试：用真实 face_id（step0=2 / step1=7）并把 `activeStepIndex` 指向有 faces 的步，断言 `dispatch` 结果或 toast/剪贴板，而非只断言注册。
5. 记帐：WP-G2 REPORT（42→43、S、P0/P1 状态、§5.1 表、§13 复现命令）、`logs/catalog-stats.log` 与 `quality-greps.log` 的 42；`docs/GUI_OVERHAUL_REPORT.md` G2 行"视口键序已修"待 P1-2 真正关闭后再确认。
6. 原 §④ 其余 P2 仍开放：报告数字口径、⌘K Tab 仅提示/无 last-interrupted、命令行参数追问/光标插入/后端语义错误回流、mock 插入 toast、`menu.ts` 死代码、COMMAND_BAR 双列表、`uiStore` 双源注释等（均不阻塞）。
7. 提交卫生：`4b1a552` 混合 G4/G3 改动，建议后续按写域拆分，或在对应 WP 复审中记录归属。

### ⑧.5 复审判定

- **P0-1：关闭**（机制正确，live 路径可执行；残余测试强度/防御性属 P2）。
- **P1-1：关闭**（实现、帮助、测试一致；报告计数待记帐）。
- **P1-2：未关闭**——commit 只改了未被运行时消费的 descriptor 元数据与 UI 不读取的表，`matchViewportKey` 行为未变，且新增"表 4=iso / matcher 7=iso"自相矛盾；P 仍被 G3 吞掉。此项**必须再修**，并补行为测试后再复审。
- **P1-3：部分关闭**（W 已修；`⌘⇧P`/`⌘⇧D` 残留）。

维持 §① **有条件通过**判定。更新判定条件：**C1 ✅、C2 ✅、C3 ❌（P1-2/P1-3）、C4 ❌（P2 记帐）**。P1-2 关闭前 WP-G2 仍不得标 FREEZE（G-5"逐项可点且行为与说明一致"不成立）；P1-3 建议本轮同修；其余 P2 入 G7 清单。

---

## ⑨ 最终复审（提交 `479bb83` · 2026-12-09 01:38–01:50 实测）

> 第三轮追加复审：只复核 P1-2 / P1-3 与 FREEZE 阻塞项；§①–§⑧ 不改写（§⑧ 对 `4b1a552` 的结论保留）。基线 `master@479bb83`（2026-12-09 01:37:03），`git status -- apps/workbench-ui/src` 为空。

### ⑨.1 实测（本机复跑）

| 命令 | 实测 |
|---|---|
| `tsc --noEmit` | **exit 0，0 行输出** |
| G2 定向 vitest | **11 文件 / 81 用例 passed**（与上轮一致，无回归） |
| `src/features/viewport` 定向 | **101 用例 passed**（与 Lead 声称一致） |
| 两域合跑 | **26 文件 / 182 用例 passed** |
| 全仓 `vitest run` | **64 文件 / 526 用例 passed**，8.1 s（与 Lead 声称一致） |
| `git diff 4b1a552 479bb83 -- apps/workbench-ui/src` | **3 个源/测试文件**：`features/viewport/viewportCommands.ts`、`ViewportHUD.tsx`、`__tests__/viewportCommands.test.ts`；**`layout/shellCommands.ts` 不在变更内**（关键，见 ⑨.3） |
| 删测试 | 0；dist/`prebuilt.integrity.sha256` 随 commit 重建且二者哈希自洽（`index-std7V-ez.js` = `e4297a7d…`） |

### ⑨.2 P1-2（G3/G2 单键双表）— **关闭（运行时层）**

| 复核点 | 结论 | 证据 |
|---|---|---|
| 运行时入口 1..7 | **已修** | `viewportCommands.ts:283-298`：1 front / 2 top / 3 right / 4 iso / 5 back / 6 left / 7 bottom，与 03 §2.3 及 G2 `keys.ts:378-384` 完全一致；descriptor（`:198-217`）也一致，表/入口不再矛盾 |
| plain P 是否仍被 G3 消费 | **不再消费** | `viewportCommands.ts:308-309`：`case "p": return event.shiftKey ? "projection.toggle" : null`；`Viewport3D.tsx:382-386` 在 `command===null` 时 **return 于 preventDefault/stopPropagation 之前** → 事件冒泡到 window，G2 `keys.ts:400` 的 `p→model.pattern`（viewport 作用域）接住并打开阵列面板；G3 不再吞 P |
| Shift+P | 正确 | 仅视口聚焦时由 G3 执行 projection；G2 无 `shift+p` 绑定 → 无双执行 |
| 测试是否断言行为 | **是** | `viewportCommands.test.ts:32-56` 直接断言 `matchViewportKey`：7→bottom、2→top、3→right、4→iso、5→back、6→left、plain `p`→**null**、`P+shift`→projection、Ctrl/Meta/Alt 仍被忽略；原"7→iso"矛盾断言已删，`:128-131` 的 metadata 断言与之自洽 |
| 是否引入双执行/回归 | 否 | G3 只吞自己命中的键（`stopPropagation`），其余交给 G2；全仓 526 用例与 G2 81 条全绿 |

**残余 P2（文案，不阻塞行为/FREEZE）**：`ViewportHUD.tsx:164` 视图标签 tooltip 仍写 `（P 切换投影）`；`viewportCommands.ts:359` 右键菜单 `projection.toggle` 的键提示仍为 `"P"`。这两处与"P=阵列、⇧P=投影"新语义不一致，建议一行改成 `(⇧P)`（含对应标题）。

### ⑨.3 P1-3（菜单徽标双源）— **未关闭（Lead 声称已修，但该 commit 未包含该改动）**

- `git diff 4b1a552 479bb83 -- apps/workbench-ui/src/layout/shellCommands.ts` **为空**（`git log -- shellCommands.ts` 最后改动仍是 `4b1a552`，仅删了 W 徽标）。
- 当前树仍有两处错误徽标，且 `MenuBar.tsx:103` 无条件从 G1 `defaultKeys` 渲染，未做兜底：
  1. `shellCommands.ts:213-217`：`inspect.parameters` 仍 `defaultKeys: ["Mod+Shift+P"]`；而 G2 `keys.ts:416` 把 `mod+shift+p` 绑给 `inspect.designTable` → 用户按菜单提示得到"设计表待接线"。
  2. `shellCommands.ts:244-248`：`deliver.diagnostics` 仍 `defaultKeys: ["Mod+Shift+D"]`；G2 `KEYMAP` 无此绑定 → 活跃命令挂着死键徽标。
- 另 4 个**未实现**菜单项（`menu.cut/copy/paste/selectAll`）仍带 `Mod+X/C/V/A` 徽标（disabled + 原因可见，P2）。
- 结论：P1-3 仍为 **1/3 修（W ✅，`⌘⇧P`/`⌘⇧D` ❌）**。修复量一行（删这两条 `defaultKeys`）或 G7 把菜单徽标改读 registry `primaryChord`；`docs/GUI_OVERHAUL_REPORT.md:30` "菜单徽标已修"的表述需同步修正。

### ⑨.4 FREEZE 阻塞与剩余项

- **P0**：无。
- **P1-2**：**关闭**（行为层；2 处文案残留为 P2）。
- **P1-3**：**唯一仍未关闭的 P1**（菜单徽标 2 处 + 报告表述）。它不破坏命令执行与状态诚实（菜单项仍可点且命令真实），但属"宣传与实际绑定不一致"的诚实性遗留。**建议 FREEZE 前用一行修复**；若 Lead 明确豁免，则 WP-G2 无其他阻塞项。
- **P2 / 待办**：
  1. `ViewportHUD.tsx:164` / `viewportCommands.ts:359` 两处 stale "P" 提示（改 ⇧P）。
  2. `inspect.parameters` / `deliver.diagnostics` 两条 G1 `defaultKeys`（P1-3 的具体修复项）；未实现编辑项徽标随 G7 菜单换源一并清。
  3. P0-1 残余（§⑧.2）：`dispatch(missing)` 仍无 toast（`registry.ts:306-313`）；回归测试只断言注册、未断言执行（`selectedFaceIds:[1]` 与 mock face_id 2/7 不符，实际走 disabled 分支）——建议改用真实 face_id 并断言通知/剪贴板。
  4. 记帐：WP-G2 REPORT 未随整改更新（仍 42 绑定/518 用例/"空工作区 20/46/20"/§5.1 缺 S；实际 43 绑定、526 用例）；`logs/catalog-stats.log` 仍 42；`docs/GUI_OVERHAUL_REPORT.md` §8 结论仍写"522"、§2 G2 行"菜单徽标已修"不实。
  5. **门禁证据新鲜度（流程项）**：`docs/evidence/waves/adhoc/gates.log:1-3` 的 PROVENANCE 为 `HEAD: 4b1a552`（且当时 `src` 无修改），而最终 `479bb83` 之后又重建了 dist/manifest；即 `ALL_GATES=1` 记录先于最终 bundle。Rust 门禁不受 TS 改动影响，但 G-2/G-3 若要引用该证据，建议在 `479bb83` 上重跑 UI/离线门禁（U1–U6）或在报告中注明证据对应 `4b1a552` 的 bundle。本轮未复跑 cargo 门禁（沿用本文"未做"口径）。
  6. 原 §④/§⑧ 其余 P2 保持开放：⌘K Tab 仅提示、无 last-interrupted、命令行参数追问/光标插入/后端语义错误回流、mock 插入 toast、`menu.ts` 死代码、COMMAND_BAR 双列表、`uiStore` 双源注释等。

### ⑨.5 复审判定

维持 **有条件通过**。条件表更新：**C1 ✅（P0-1 关闭）、C2 ✅（P1-1 关闭）、C3 ⚠️（P1-2 关闭；P1-3 未关闭）、C4 ⚠️（P2 记帐）**。P1-2 的运行时冲突已真正消除且测试改为行为断言，可判关闭；**P1-3 是当前唯一剩余的 P1 级开放项**（且与 Lead 本轮描述不符），建议 FREEZE 前一行修复或显式豁免；其余均降 P2/待办，不阻塞 WP-G2 退出。

---

## ⑩ 终审确认（提交 `d20954c` · 2026-12-09 01:46–02:00）

- 实测：`tsc` 0 错；全仓 **64 文件 / 526 用例**全绿（G2 81、viewport 101 无回归）；`git status -- src` 干净；dist 三文件哈希与 `prebuilt.integrity.sha256` 逐一相符；无删测试。
- **P1-3 关闭**：`shellCommands.ts:213-218/244-249` 已删 `inspect.parameters` 的 `Mod+Shift+P` 与 `deliver.diagnostics` 的 `Mod+Shift+D`（W 仍无徽标）；本机脚本重扫 27 个带 `defaultKeys` 的菜单项，与 G2 `KEYMAP` **真实冲突 0**（仅余 4 个 disabled 未实现项的 native 徽标，P2）。
- **P2 关闭**：`ViewportHUD.tsx:164` 与 `viewportCommands.ts:359` 均改 `⇧P`；`registry.ts:306-313` 的 `missing` 现 `notifyCommand({kind:"warning"})`，不再静默；context 用例改用 face_id `2`（`CommandPalette.test.tsx:150`）。
- 残余（均 P2，不阻塞）：context 用例仍只断言注册（face 2 不在默认 `activeStepIndex` 快照，"runs" 名强于断言）；WP-G2 REPORT/日志的 42→43、518→526 记账未更新。
- G7 项（非 G2 代码阻塞）：`gates.log` provenance 已为 `d20954c`，但 `gates.summary` 当前 **0 字节（后台重跑中）**；G-2/G-3 终值以该次完成后为准，建议作为 Phase-17 总验收前置条件。
- **终审结论：G2 可判 FREEZE**——P0×1、P1×3 全部关闭，仅剩 P2/记账项与在途的 G7 门禁重跑。
