# WP-G4 · 特征树 / 代码编辑器 / 时间线抽屉 — 交付报告

| 项 | 值 |
|---|---|
| 工作包 | **WP-G4**（Phase 17 GUI 深度重构 · W3） |
| 状态 | **完成**（G4 作用域 `tsc --noEmit` 0 错；G4 单测 **7 文件 / 90 条全绿**；全仓快照 62 文件 / 515 条全绿） |
| 日期 | 2026-12-08 |
| 基线 | `master@7a9e579` + 并行波次工作树（G0/G1/G2/G3/G5/G6 已落地，未 commit） |
| 写域 | `src/features/{tree,editor,timeline}/**`、`src/store/timelineStore.ts`、`docs/evidence/gui_waves/WP-G4/**`（**纯新增文件；未改任何既有 tracked 文件**） |
| 依据 | `docs/GUI_OVERHAUL_PLAN.md` §3/§4/§5/§5.1；`gui_research/03` §4；`01` §4.2 T15、§5.2；`05` §3.3/§3.4；`WP-G0/REPORT.md`；`WP-G1/REPORT.md`（`panelApi` 冻结接口）；`WP-G3/REPORT.md`（视口契约） |
| 规模 | 37 个新文件：产品代码 **4,222 行**（含 barrel/labels/adapter）、测试 **1,285 行 / 90 条**、测试夹具 126 行 |

---

## 0. 摘要（给 Lead 的 8 行）

1. **三块界面全部围绕"构造快照链 ↔ 文本 DSL"这一产品本体**：树是 `cadStore.steps` 的纯投影，编辑器是 `sourceCode` 的受控视图，时间线是 `activeStepIndex/growthProgress` 的播放器；**没有第二份文档状态**。
2. **回滚两种语义被严格分开并如实标注**：R1 查看回滚（只改 `activeStepIndex`，不调内核）与 R2 截断预览（`source.slice(0, end_byte)` → `syncWithBackend` **真实重算**，文档零改动，可退出恢复）。
3. **自研零依赖编辑器**：`textarea` + 同步 `<pre>` 高亮层 + 行号 gutter + 当前行/诊断行标记 + Tab/⇧Tab + ⌘/Ctrl+Enter；语法高亮覆盖 30 个内核真实算子 + 6 个别名（`syntax.ts`，0 新增依赖，无 Monaco/CodeMirror）。
4. **错误标注诚实降级**：当前唯一诊断来源是 `cadStore.lastError` 文本；`diagnostics.ts` 只识别 `Syntax error at L:C` / `line L:C` 等可解析格式，UI 明写"错误位置来自内核报错文本"，解析不到就**不画标记**。
5. **`spanLink` 冻结 API**：`focusSpan / subscribeSpanFocus / publishCursorLine / subscribeCursorLine`（+ `FOCUS_HIGHLIGHT_MS=1500`），树→编辑器 1.5s 高亮、编辑器光标→树按 `source_span` 包含关系高亮；Lead/视口只订阅、不改实现。
6. **rAF 播放**：纯函数积分器 + 单 rAF 循环（替换旧 `setInterval(40ms)`），帧差 clamp 200ms，1.0× 每步 1s，末步循环回第 1 步；按钮 tooltip 明写"基于快照的 UI 动画，非后端 4D"。
7. **一切未接线动作都是 pending**：增/删/重命名/抑制（G4b 文本事务）、打开文件（G6 导入向导）、按步导出（无后端通道）、真实服务端回滚（MCP-only）——禁用按钮带可见原因，**无伪造编辑**。
8. **与 G1/G3 的接口已对齐**：提供 `FeatureTreeSlotPanel / CodeEditorSlotPanel / TimelineSlotPanel`（G1 `registerPanel` 裸体面板）、`focusFeatureTreeFilter()`（G1 左 dock 标题行过滤按钮）、`timelineCommandApi`（G2 `CommandHost.timeline` 的 standalone 适配器）；视口联动**无需回调**——G3 的 `Viewport3D` 直接订阅 `cadStore.activeStepIndex/growthProgress`。

---

## 1. 交付物清单与三段组件

### 1.1 特征树 `features/tree/`（左 dock 常驻）

| 文件 | 行数 | 职责 |
|---|---:|---|
| `model.ts` | 442 | 纯模型：`OP_KIND_META`（24 个 `ConstructiveOpKind` → 图标/中文名）、体积增量 `NumberFormatSpec`、四态状态投影、行模型、过滤、`truncateSourceAtStep`（R2 截断，字节优先/行后备） |
| `useFeatureTree.ts` | 350 | 状态与行为：store 订阅、过滤、分组折叠、R1 `activateStep`、R2 `startPreview/exitPreview`、备份/恢复、源码变化时的 stale 检测、卸载清理 |
| `FeatureTreePanel.tsx` | 332 | 面板组装：G0 `Panel`（单标题行 + 只读徽标）→ `TreeToolbar` → 预览横幅 → 基准分组 → 行 + 内联 `RollbackBar`；空态/过滤空态 |
| `TreeRow.tsx` | 120 | 单行：序号/图标/`feature_name`/`L行号`/`±cm³`/`StatusPill`/非水密标记；`data-*` 暴露状态供验收断言 |
| `RollbackBar.tsx` | 272 | 回滚条：`role=slider`（←→/Home/End）+ 可点/可拖轨道 + 每步 tick + R2 预览/退出按钮 + R1/R2 标签 |
| `TreeToolbar.tsx` | 144 | 过滤输入、展开/折叠全部、只读说明、**禁用的增/删/重命名/抑制**（`title`=原因） |
| `FeatureTreeSlotPanel.tsx` | 29 | G1 `registerPanel` 用的裸体包装（shell 拥有唯一标题行） |
| `filterApi.ts` | 55 | `registerFeatureTreeFilterController / focusFeatureTreeFilter`（G1 标题行"过滤"按钮的接线缝） |
| `labels.ts` | 74 | G4 专属 zh-CN 文案（i18n 合并见 §10.5） |
| `index.ts` | 52 | barrel（面板/包装/hook/model/labels/filterApi） |
| `fixtures.ts` | 126 | **仅测试**：带真实字节 span 的 DSL + 快照链种子 |
| `model.test.ts` | 183 | 17 条纯函数测试 |
| `FeatureTreePanel.test.tsx` | 274 | 17 条组件 + G1 槽位集成测试 |

### 1.2 代码编辑器 `features/editor/`（中/左侧面板）

| 文件 | 行数 | 职责 |
|---|---:|---|
| `syntax.ts` | 421 | 零依赖 DSL tokenizer：关键字/注解/30 算子+6 别名/选择器函数与谓词/轴/数字/单位/字符串/注释/管道/逻辑/标点/非法；`tokenizeLines()` 行投影；`TOKEN_CLASSES` 只映射到 G0 token 类 |
| `diagnostics.ts` | 106 | 内核错误文本 → 行/列（5 种格式），`resolveDiagnosticLine` 钳制到文档；诚实性注释写明"后端尚无结构化 diagnostics" |
| `spanLink.ts` | 166 | **冻结联动 API**（树↔编辑器↔视口），异常订阅者隔离，`resetSpanLinkForTests` |
| `useEditorState.ts` | 335 | 受控文档读取、光标行列/发布、span 订阅+滚动+1.5s 高亮、Tab/⇧Tab 缩进、⌘/Ctrl+Enter 重算、pending/诊断/所属步 |
| `CodeEditorPanel.tsx` | 271 | `textarea` + 高亮 `<pre>` + gutter + 错误横幅 + pending 细进度条 + 页脚（行/列、行数、步数、快捷键） |
| `EditorGutter.tsx` | 89 | 行号、当前行、span 高亮列、诊断红点（tooltip=原文） |
| `CodeEditorSlotPanel.tsx` | 24 | G1 裸体包装 |
| `labels.ts` / `index.ts` | 38 / 42 | G4 文案 / barrel |
| `syntax.test.ts` | 143 | 11 条 tokenizer 测试（含全覆盖不变量/非法输入不抛） |
| `spanLink.test.ts` | 98 | 7 条通道/规范化/异常隔离测试 |
| `CodeEditorPanel.test.tsx` | 205 | 15 条渲染/受控同步/键盘/诊断/联动测试 |

### 1.3 时间线抽屉 `features/timeline/`

| 文件 | 行数 | 职责 |
|---|---:|---|
| `TimelineDrawer.tsx` | 252 | 独立抽屉（88px 展开 / 22px 折叠轨道条）+ **embedded 模式**（G1 底槽单行裸体）；全局 Space/Home/End/←→（带 editable/button/modifier 守卫） |
| `TimelineTrack.tsx` | 105 | 步进 chips（序号/名称/L 行/Δcm³、`aria-current`、自动滚入视口） |
| `PlaybackControls.tsx` | 172 | ◀ ▶ ▶︎、0.5/1/1.5/2×、进度滑杆、`n/N`、pending 导出、折叠按钮；`compact` 变体供 G1 槽位 |
| `usePlaybackLoop.ts` | 108 | 纯函数 `advancePlayback` + 单 rAF 循环（elapsed-based、200ms clamp、循环） |
| `TimelineSlotPanel.tsx` | 26 | G1 底槽裸体包装（embedded） |
| `commandHost.ts` | 38 | `timelineCommandApi`（G2 `CommandHost.timeline` 适配器，standalone 抽屉用） |
| `labels.ts` / `index.ts` | 42 / 34 | 文案 / barrel |
| `usePlaybackLoop.test.tsx` | 162 | 9 条积分器 + fake-timers rAF 循环测试 |
| `TimelineDrawer.test.tsx` | 195 | 14 条布局/键盘/控制/折叠/导出 pending/embedded 测试 |
| `src/store/timelineStore.ts` | 71 | 仅**展示态**：抽屉折叠（localStorage `aether.timeline.collapsed`），播放状态仍在 `cadStore` |

> **未创建 `src/store/editorStore.ts`**（允许但不必要）：编辑器的文档/参数/状态全部直接读写 `cadStore`，再加一层 store 会制造第二份真相，违反本 WP 质量红线；光标/选区/高亮是纯 UI 瞬态，留在 hook 内。

### 1.4 测试规模

| 文件 | 条数 | 覆盖 |
|---|---:|---|
| `tree/model.test.ts` | 17 | 体积 cm³ 格式化、算子元数据、四态状态、行/游标归属、过滤/汇总、字节/行截断、越界 |
| `tree/FeatureTreePanel.test.tsx` | 17 | 行渲染、active/after-rollback、只读禁用的 4 个动作、基组折叠、点行 setActive+spanFocus+onStepActivate、光标高亮、回滚条键盘、过滤/空态、**预览真实调用 sync 且退出恢复**、预览失败保留原链、末步禁用原因、状态徽标/非水密、G1 槽位注册、过滤桥 |
| `editor/syntax.test.ts` | 11 | 各类 token、30 算子/别名、轴/选择器、非法输入不抛、全覆盖不变量、行投影 |
| `editor/spanLink.test.ts` | 7 | focus 规范化/nonce/字节列字段、退订、异常隔离、光标去重、1.5s 常量 |
| `editor/CodeEditorPanel.test.tsx` | 15 | 行号/高亮、store 同步（无第二 buffer）、pending 条、Tab/⇧Tab、Ctrl/⌘Enter、按钮重算、诊断行标记+来源标注+无法解析不画点、span 滚动+1.5s 清除、光标发布、纯缩进函数、G1 槽位 |
| `timeline/usePlaybackLoop.test.tsx` | 9 | 积分器（进度/跨步/速度/循环/零步）、fake-timers rAF 推进/跨步/回绕/暂停/空步 |
| `timeline/TimelineDrawer.test.tsx` | 14 | 展开布局/诚实标注、chip 选中、←→/Home/End、Space+editable 守卫+modifier 忽略、播放/速度/进度/prev-next、导出 pending 原因、空轨道、88↔22 折叠+localStorage、折叠计数、embedded 单行+G1 注册、G2 host 适配器 |
| **合计** | **90** | 全部通过（见 `logs/vitest-g4.log`） |

---

## 2. 数据映射表（`cadStore.steps` → 树行 / 时间线）

`ConstructiveStepSnapshot` 是唯一数据源；所有显示都从它派生，**不新增文档字段**。

| `steps[i]` 字段 | 特征树行 | 时间线 chip | 说明 / 格式化 |
|---|---|---|---|
| `step_index` / 数组下标 | 序号 `①…⑳`（>20 用 `#n`） | `①` + `aria-label` "第 n 步" | `ordinalLabel()` |
| `op_kind` | 图标 + 中文名（`OP_KIND_META`，24 种枚举全映射） | 仅 `title` 显示 | 未知 `op_kind` → 中性 Box 图标 + 原字符串（不隐藏） |
| `feature_name` | 主文本（`font-mono`，溢出 `truncate`，完整名在 tooltip） | chip 文本 | 不重命名、不改写 |
| `source_span.start_line` | `L12`（等宽右对齐） | `L12` | 点击行 → `focusSpan` 滚动编辑器 |
| `source_span.end_line` | tooltip `L12–L13` | — | 光标归属判定用 `start_line ≤ line ≤ end_line` |
| `source_span.start_byte/end_byte` | R2 预览截断点 | — | `end_byte` 为 exclusive；字节不可信时回退到行 |
| `volume_delta_mm3` | `+128 cm³` / `-3.2 cm³`（`VOLUME_DELTA_SPEC`：unit `cm³`, factor 0.001, precision 2, trim, showSign） | 同格式化 + 符号色 | 使用契约自带 delta（= `after-before`；连续快照链中等于"与上一步体积差"），**不从别处推算**；非有限值 → `—` |
| `is_watertight === false` | 红色小圆点 + tooltip + 工具条"非水密 n" | — | 形状+文本双通道；真 BS 状态不隐藏 |
| `healing_warning` | `StatusPill degraded` 文本"自愈"，detail `请求 → fallback mm` | tooltip | 后端 per-feature 结构化字段 |
| `fillet_checks.status === "unverifiable"`（防御读取） | `StatusPill unknown` 文本"不可核验（UNKNOWN）" | — | 契约尚未声明该字段 → `StepDiagnosticExtras` 防御读取；缺失 = 不显示，不当绿 |
| `degraded === true`（防御读取） | `StatusPill degraded` 文本"降级" + 原因 | — | 多体聚合等降级快照 |
| `execution_time_ms` | tooltip `12.1 ms` | chip tooltip | 不占行宽 |
| `activeStepIndex`（store） | 行 `data-active` / `aria-current=step`，其后行 55% 透明度 | chip `aria-current` + 自动滚入 | 回滚点之后仅**视觉弱化**，点击仍可查看（R1 语义） |
| `growthProgress`（store） | — | 进度条/折叠轨道条 | 由 rAF 循环驱动 0→1 |
| `pendingBackendSync`（store） | 工具条预览中状态/横幅 | `timeline-pending` chip | 旧字段首次有真实消费者 |

---

## 3. 回滚的两种语义（R1 / R2）与"真回滚"差距

03 §4.3 要求两种语义**分开做、分开标注**；本 WP 实现 R1 + R2，R3 仍 pending。

| | **R1 查看回滚（View rollback）** | **R2 语义回滚预览（Preview rollback）** | R3 真模型回滚（未实现） |
|---|---|---|---|
| 入口 | 点行 / 点回滚轨道 tick / `role=slider` 键盘 ←→ Home End / 时间线 chip | 回滚条 "回滚到此处（预览）" | 需要 `aether_rollback_to_feature`（仅 MCP）或后端新端点 |
| 副作用 | 仅 `cadStore.setActiveStepIndex(i)` | ① 截断源码 → ② `syncWithBackend(truncated)` 真实重算 → ③ 备份原快照链 → ④ 视图切到第 i 步 | 会改变内核工作区活动实体/句柄 |
| 内核调用 | **无** | live：`POST /api/evaluate`；mock：本地确定性重建 | 真实服务端回滚（保留 ID/引用） |
| 文档（`sourceCode`） | 不变 | **不变**（只把截断文本作为 override 传入，从不 `setSourceCode`） | 不变（但工作区语义变化） |
| 用户可见标注 | `R1` 角标、行弱化、回滚点内联 | 顶部橙色横幅 **"预览中（未修改文档）"** + "内核 /api/evaluate：真实重算" / "离线 mock：本地重建快照" + `R2` 角标 + 退出按钮 | — |
| 退出方式 | 直接点别的步（无需恢复） | "退出预览" → 恢复预览前的 **完整快照备份**（steps/parameters/activeStepIndex/backendStatus/pendingBackendSync/lastError/geometryRevision/mesh 字段），不重新求值 | — |
| 失败语义 | 无失败 | `syncWithBackend` 失败时 store 不改 steps（原链天然保留）→ 横幅 `role=alert` 显示内核原文，预览结束；**不假装成功** | — |
| 额外保护 | — | ① 截断后 `removedCharacters<=0`（如 mock 伪造 span）→ 拒绝预览并说明；② 预览期间源码变化 → 若快照链仍是预览产物则自动恢复备份并显示"预览已结束"；③ 面板卸载 → 自动恢复备份；④ 已在最后一步 → 按钮禁用 + 可见原因 | — |

**截断实现（`truncateSourceAtStep`）**：
1. 字节路径（计划指定）：`end_byte` 为整数、`0 < end_byte ≤ len`、`end_byte > start_byte` → `source.slice(0, end_byte)`（方法标注"字节"）。
2. 行后备：mock provider 的 span 是伪造的（`start_byte=end_byte=0`，审计 R-7）或后端返回 0 字节 span → 保留 `1…end_line` 整行（方法标注"行"）。
3. 已知限制：同一行多语句时按字节截断可能产生语法错误；预览会**如实显示内核错误**而不是静默。方法（字节/行）显示在横幅里。

---

## 4. `spanLink` 冻结 API（跨组件/视口联动）

文件：`src/features/editor/spanLink.ts`（barrel 再导出）。**G4 之后只允许新增，不允许改签名。**

```ts
export interface SpanLinkSpan {
  readonly startLine: number;        // 1-based
  readonly endLine?: number;
  readonly startCol?: number;
  readonly endCol?: number;
  readonly startByte?: number;
  readonly endByte?: number;
}
export interface SpanFocusRequest { readonly span: SpanLinkSpan; readonly nonce: number }

export function focusSpan(span: SpanLinkSpan): void;
export function subscribeSpanFocus(listener: (request: SpanFocusRequest) => void): () => void;
export function getSpanFocus(): SpanFocusRequest | null;
export function clearSpanFocus(): void;

export function publishCursorLine(line: number | null): void;
export function subscribeCursorLine(listener: (line: number | null) => void): () => void;
export function getCursorLine(): number | null;

export const FOCUS_HIGHLIGHT_MS = 1500;
```

语义与保证：
- **树 → 编辑器**：`TreeRow` 点击 → `setActiveStepIndex` + `focusSpan({startLine,endLine,startByte,endByte})`；编辑器滚动到 `startLine` 并高亮 `startLine…endLine` **1.5s** 后自动清除。
- **编辑器 → 树**：`textarea` 的 `select/keyup/click/focus/onChange(layout effect)` 计算 1-based 行 → `publishCursorLine`；树用 `stepIndexForLine()`（span 包含、同一行取后者）高亮 `data-cursor`。**不改变 `activeStepIndex`**，避免打字时视口跳步。
- **视口（留给 Lead/G3）**：G3 的 `Viewport3D` 已直接订阅 `cadStore.activeStepIndex/growthProgress`，所以**行点击自动切换视口快照，无需再接线**；若视口需要"按 span 高亮某特征"，订阅 `subscribeSpanFocus` 即可（G4 不 import 视口）。
- 异常隔离：任一订阅者抛错只在该 DEV 下 warn，不影响其他订阅者；`nonce` 保证同一 span 重复请求也会触发。
- 生命周期：编辑器卸载时 `publishCursorLine(null)`，树不会留下悬挂高亮。

---

## 5. 语法高亮覆盖范围（`syntax.ts`）

只做**词法**着色，不做解析/校验（内核是唯一解析器，UI 不伪造"语法正确"）。

| 类 | 内容 | 样式（G0 token 类） |
|---|---|---|
| 关键字 | `let` `param` `sketch` `surface` `part` `mate` | `text-status-purple` |
| 注解 | `@param` `@datum` `@geometric_tolerance`（其他 `@xxx` 按注解着色，不报错） | `text-status-purple` |
| 管道 | `|>` | `text-status-cyan` |
| **算子（30 个 canonical）** | `box` `extrude` `revolve` `sweep` `cylinder` `sphere` `cone` `torus` `nurbs_patch` `nurbs_surface` `gear` `helix` `thread` `boolean_union` `boolean_intersect` `boolean_subtract` `drill_hole` `counterbore` `pattern_circular` `linear_pattern` `mirror` `translate` `rotate` `scale` `rib` `fillet` `chamfer` `shell` `loft_g3` `sweep_profile` | `text-status-cyan` |
| 算子别名（6 个） | `frustum` `involute_gear` `helical_sweep` `metric_thread` `hole_wizard` `blend_surface` | `text-status-cyan` |
| 选择器函数 | `faces` `edges` `vertices` | `text-status-indigo` |
| 选择器谓词 | `convex` `concave` `smooth` `plane` `cylinder` `normal` `normal_parallel` `axis_max` `axis_min` `parallel` `from_feature` `adjacent_to` `within_sphere` `within_box` | `text-status-indigo` |
| 轴 | `+X/-X/+Y/-Y/+Z/-Z` | `text-status-pink` |
| 数字 | 整数/小数/科学计数（`120.000`、`.5`、`1e3`） | `text-status-teal` |
| 单位 | `mm` `cm` `m` `in` `deg` `rad` `N` `MPa`（紧邻/跟随数字时按单位，裸词仍是标识符） | `text-ink-3` |
| 字符串 | `"…"`，未闭合 → 到行尾并标 `invalid`（不抛错） | `text-status-green` / 红波浪 |
| 注释 | `// …` 到行尾 | `text-ink-4 italic` |
| 逻辑/标点 | `&&` `||` `!` / `= ( ) [ ] , ; :` 等 | cyan / ink-3 |
| 非法字符 | 无法识别的字符 → `invalid`，**不中断、不抛错**，且 token 全覆盖（`concat(values) === source`，light 层与 textarea 永远逐字节对齐） | 红波浪下划线 |

> 算子名单来源：`05_kernel_capability_matrix.md` §3.3 的 29 个表格行 + §3.8 明确引用的真实算子 `sweep_profile`（`aether-lang/src/evaluator.rs:2653`）共 **30 canonical**；别名取同表"别名"列（6 个）。`syntax.test.ts` 断言 `DSL_OPERATORS.length === 30` 且逐个可着色。

---

## 6. 错误标注：来源与限制（诚实口径）

- **唯一来源**：`cadStore.lastError`（字符串）。后端 `POST /api/evaluate` 失败目前不返回结构化 `diagnostics`（03 §4.6 缺口 B2）；`healing_warning` 才是 per-feature 结构化字段（已在树行显示）。
- **解析器**（`diagnostics.ts`）只认 5 种明确格式：
  1. `Syntax error at L:C`
  2. `line L, column C`
  3. `L:C`（紧凑型）
  4. `line L[:C]`
  5. `error/parse/syntax/expected/unexpected/invalid … L:C` 兜底
- **UI 行为**：gutter 红点（tooltip=内核原文）+ 该行 overlay 波浪下划线 + 顶部 `role=alert` 横幅；横幅显式写 **"错误位置来自内核报错文本（唯一诊断来源）"**，并显示 `内核报错定位：L4:5`。
- **不撒谎**：文本不含可识别位置 → **不画任何标记**，只显示原文并写"内核报错未给出可解析的行号"；内核给的行号超出文档 → 标记钳制到最后一行，tooltip 仍保留原始行号。
- **限制**：只取第一个匹配；行内列号不画列级下划线（只整行）；没有 code/feature/offending 字段；等后端结构化 diagnostics 落地后，用同一 `KernelDiagnostic` 形状替换解析器即可（UI 不用二次返工）。

---

## 7. rAF 播放实现细节（`usePlaybackLoop.ts`）

- **单循环**：`useEffect([isPlaying])` 内一次 `requestAnimationFrame` 自链；`cancelAnimationFrame` 清理；`isPlaying=false` 立即停机。
- **时间基准**：用 rAF 时间戳 `now - last`，`clamp(0, 200ms)`；后台标签页恢复不会瞬移多步。
- **纯函数积分器**（可测）：`advancePlayback({progress, stepIndex, stepCount, elapsedMs, speed})`：
  - `duration = PLAYBACK_STEP_MS(1000) / speed`；`progress += elapsed/duration`；
  - `progress ≥ 1` 时进位到下一步并保留余数；末步 → `stepIndex=0`（循环）并返回 `wrapped=true`；
  - `stepCount=0` → 全零（play 按钮在无步时禁用，且循环会把 `isPlaying` 关掉，拒绝假播放）。
- **速度**：0.5/1/1.5/2×（`SegmentedControl`，radio 语义）；速度变化在下一帧生效，不重置进度。
- **只画 UI**：`growthProgress` 与 `activeStepIndex` 都写回 `cadStore`（G3 视口消费：当前代际网格按 progress 重建，跨步再重建新快照），横幅/tooltip 明写"UI 播放（基于快照的动画）"、title 里写清"内核没有实时 4D 播放通道（`aether_play_constructive_animation` 只是状态位）"。
- **测试**：`vi.useFakeTimers({toFake:[…requestAnimationFrame…performance…]})` + `vi.advanceTimersToNextFrame()`（9 条，含跨步/回绕/暂停/空步）。
- **键盘**：`window` 单一监听（Space 播放/暂停、Home/End 首尾、←/→ 步进）；守卫：`defaultPrevented`、Ctrl/Meta/Alt、input/textarea/select/contentEditable/`role=textbox|spinbutton`、Space 再排除交互元素（button/radio/slider）以防双触发；G2 目前没有绑定 Space/Home/End/←→（只有 `mod+j` 抽屉开关），无冲突。

---

## 8. 测试清单（90 条，全部通过）

见 §1.4 表。补关键行为断言：

| 需求 | 断言位置 |
|---|---|
| 行渲染/序号/图标/体积/状态 | `FeatureTreePanel.test.tsx`（行内容、`status-pill`、`data-status`） |
| 点击设置 `activeStepIndex` + 编辑器联动 | `clicking a row sets activeStepIndex and focuses the source span` |
| 过滤/空态/过滤空态 | `filters rows…`、`shows an empty state…` |
| **回滚预览真实调 sync 且退出恢复** | `truncates, calls syncWithBackend and restores the chain on exit`（断言 sent source = `slice(0,end_byte)`、`sourceCode` 不变、退出后 steps 长度/active 恢复） |
| 预览失败保留原链 | `keeps the original chain and reports the kernel error…` |
| tokenizer 各类 token / 非法不抛 | `syntax.test.ts` 11 条（含全覆盖不变量 `tokensToText === source`） |
| 行号/错误行标记/spanLink 滚动高亮/store 同步 | `CodeEditorPanel.test.tsx` 对应 4 条 |
| rAF 播放推进/速度/键盘步进/折叠/导出 pending | `usePlaybackLoop.test.tsx` 9 条 + `TimelineDrawer.test.tsx` 14 条 |
| G1 panelApi 集成 | 三个 feature 各自的 slot 包装测试 + `registerPanel` 断言 |

---

## 9. 实测命令与输出（本机，2026-12-08）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

# ① 类型检查（全仓）
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
# → 0 行输出 / exit 0 / 3.18s（logs/tsc.log；G4 作用域 0 错）

# ② G4 单测
node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/tree src/features/editor src/features/timeline
# → Test Files 7 passed (7) / Tests 90 passed (90) / vitest 3.01s（logs/vitest-g4.log）

# ③ 全仓单测（并行波次快照）
node "$PNPM" --dir apps/workbench-ui exec vitest run
# → Test Files 62 passed (62) / Tests 515 passed (515) / 8.62s（logs/vitest-full.log）
```

约束核查（`logs/constraints.log`）：
- 新增依赖 **0**（`package.json` 无 diff）；Monaco/CodeMirror/Prism 真实 import **0**；
- G4 源码硬编码 hex **0**；外链 URL **0**；
- G4 作用域 tracked 修改 **0**（全部为新增 untracked 文件）；
- `cadStore.ts` / `api/**` / `App.tsx` / `layout/**` / `commands/**` / `dist/` / `prebuilt.integrity.sha256` **未被 G4 触碰**（工作树中的既有修改属于并发 G1/G2/G5/G6/Lead，见各自 REPORT）；
- 旧组件 `AstCodeEditor.tsx`、`ConstructiveTimeline.tsx` 保留且未改；旧测试未删改。
- 未执行：`vite build` / dist 重建 / manifest / cargo / 截图（按计划归 Lead 的 G7 集成与打包，本 WP 不碰 dist）。

---

## 10. Pending 清单（全部有可见原因，不伪造）

| # | 项 | 状态 | 原因/去向 |
|---|---|---|---|
| 10.1 | 特征 增/删/重命名/抑制 | **禁用** | 需要"写回 DSL + 重新求值"的文本事务层（G4b）与后端特征命名/抑制语义；按钮 `disabled` + `title`="需 G4b/后端支持…"+ 工具条常驻只读说明 |
| 10.2 | 打开文件（空态引导） | **禁用** | `/api/import/*` 已存在但 UI 通道归 G6 导入向导；注明"打开文件由 G6 接线" |
| 10.3 | 空态"载入示例数据" | 条件启用 | 仅 mock 构建（`VITE_USE_MOCK=1`）可真实调用 `ensureMockDataLoaded`；其他构建禁用并说明 |
| 10.4 | 按步导出 | **禁用** | `/api/export/*` 导出内核**当前活动实体**（整份文档），无按快照步导出端点；`aether_rollback_to_feature` 仅 MCP 且会改工作区状态 → 需 G6/后端接线 |
| 10.5 | i18n 词条合并 | Pending（Lead） | `i18n/zh-CN.ts`/`en.ts` 属 G0 写域，本 WP 未改；G4 专属文案在 `features/*/labels.ts`（zh-CN）。需合并的键：`tree.*`（约 40 条：标题/过滤/回滚/预览/空态/只读/待接线）、`editor.*`（约 20 条）、`timeline.*`（约 25 条）。共享词汇已用现有 i18n 键（`inspect.tree`、`common.close` 等） |
| 10.6 | 悬停特征行 → 编辑器波浪下划线（03 §4.5 第三行） | 未实现（P2） | 需要新增 hover 通道；`spanLink` 当前只冻结 focus/cursor 两通道，Lead 可扩（不改现有签名） |
| 10.7 | 树/时间线虚拟化 | 未实现 | 当前行直接渲染（steps 数十至数百无压力）；`VirtualList` 不易插入变高回滚条/分组节点；超过 ~1k 步时由 Lead 决策（03 §4.6） |
| 10.8 | R3 真模型回滚 / 撤销重做（history） | Pending（G4b） | `aether_rollback_to_feature` 仅 MCP；文本事务历史层不在本 WP 范围 |
| 10.9 | G2 命令宿主（`selection.deleteSelectedFeature` / `rollbackToSelectedStep` / `history` / `tree.focus`） | 未注册 | 语义依赖 G4b 文本事务；不注册可让 G2 命令保持诚实 pending（`hostRequirement("G4", …)`）。`panel.timeline.toggle` 在 G1 外壳下应由 G1 提供（`useUiStore.toggleTimeline`）；standalone 抽屉用本 WP `timelineCommandApi` |
| 10.10 | G1 左 dock 标题行"过滤"按钮 | 桥已提供，启用由 Lead 决定 | `focusFeatureTreeFilter()` / `registerFeatureTreeFilterController()` 已导出并测试；`layout/**` 非本 WP 写域。标题行"刷新"未接（编辑器标题栏已有真实"重新求值"） |
| 10.11 | 编辑器括号匹配/本地语法校验 | **有意不做** | 无前端解析器；求值与合法性以内核为准，错误由内核文本回传，避免"UI 说合法但内核拒绝"的假绿 |
| 10.12 | 树行"抑制后下游失效预演" | Pending | 依赖 10.1 的事务层（03 §4.4） |

---

## 11. 集成说明（导出名 / 挂载位置 / 与 G3 视口联动）

### 11.1 导出面（barrel）

```ts
import {
  FeatureTreePanel, FeatureTreeSlotPanel, useFeatureTree,
  focusFeatureTreeFilter, registerFeatureTreeFilterController,
  buildTreeRows, formatVolumeDelta, truncateSourceAtStep,
} from "./features/tree";

import {
  CodeEditorPanel, CodeEditorSlotPanel, useEditorState,
  focusSpan, subscribeSpanFocus, publishCursorLine, subscribeCursorLine,
  tokenize, parseKernelDiagnostic, FOCUS_HIGHLIGHT_MS,
} from "./features/editor";

import {
  TimelineDrawer, TimelineSlotPanel, TimelineTrack, PlaybackControls,
  usePlaybackLoop, advancePlayback, timelineCommandApi,
  TIMELINE_HEIGHT_EXPANDED, TIMELINE_HEIGHT_COLLAPSED, useTimelineStore,
} from "./features/timeline";
```

### 11.2 挂载位置（G1 `layout/panelApi.ts`，冻结接口）

**不要在外壳里加第二层标题行**（一区一标题）：注册 **SlotPanel** 包装（`chrome={false}` / `embedded`），shell 拥有唯一 `Panel` 标题行。建议注册位置：

| 槽位 | id | 组件 | order | 说明 |
|---|---|---|---:|---|
| `left` | `tree.feature` | `FeatureTreeSlotPanel` | 10 | 设计历史（默认首 tab） |
| `left` | `editor.source` | `CodeEditorSlotPanel` | 20 | 源码编辑器；与树同槽 → G1 自动渲染 G0 `Tabs` |
| `bottom` | `timeline.playback` | `TimelineSlotPanel` | 10 | G1 的 88/200/22 抽屉 body（embedded 单行，适配 G1 Panel body 高度） |

```tsx
// App 或 G1 集成层（Lead 的写域），示例：
useEffect(() => {
  const unregister: Array<() => void> = [
    registerPanel("left",   { id: "tree.feature",      titleKey: "inspect.tree",        icon: "History",      component: FeatureTreeSlotPanel, order: 10 }),
    registerPanel("left",   { id: "editor.source",     title: "AetherScript",           icon: "Braces",       component: CodeEditorSlotPanel,  order: 20 }),
    registerPanel("bottom", { id: "timeline.playback", titleKey: "panel.timelineTitle", icon: "AlignJustify", component: TimelineSlotPanel,    order: 10 }),
  ];
  return () => unregister.forEach((fn) => fn());
}, []);
```

> 右 dock / 中区：编辑器也可注册到 `right`（`order` 自定）。若 Lead 想保留独立 88px 抽屉（不走 G1 的 `layout/TimelineDrawer`），直接挂 `<TimelineDrawer />`（自带 88/22 折叠与 `timelineStore` 记忆）。

### 11.3 与 G3 视口的联动（已可用，零接线）

- **自动**：G3 `Viewport3D` 直接订阅 `cadStore.activeStepIndex` / `growthProgress` / `selectedFaceIds`；因此**树行点击 R1、时间线 chip、rAF 播放、回滚预览（store 被真实重算结果替换）都会自动反映到视口**。本 WP 未 import 视口、未新增视口接口。
- **可选增强**：视口若需要"高亮某特征对应 span/面"，订阅 `subscribeSpanFocus(({span}) => …)` 即可；树点击已发布 `{startLine,endLine,startByte,endByte}`。
- **可选回调**：`<FeatureTreePanel onStepActivate={(step) => …} />` 是纯可选缝（默认不传）；不建议再走回调重复设置 `activeStepIndex`。
- G3 提醒（`WP-G3/REPORT.md` §8.5）：拖 `growthProgress` 时视口会重建当前代际网格；播放时跨步才会换快照——与 §7 行为一致。

### 11.4 与 G2 命令/快捷键

- `panel.timeline.toggle`（`mod+j`）：G1 外壳下 `timeline: { toggleDrawer: () => useUiStore.getState().toggleTimeline() }`；standalone 抽屉用 `timelineCommandApi`（已测试）。
- `edit.deleteFeature` / `selection.rollbackToSelectedStep` / `tree.focus`：**不注册**（G4b pending，G2 会显示真实 pending 原因）；`history.undo/redo` 同。
- G2 未绑定 Space/Home/End/←→，时间线键盘无冲突。

### 11.5 G1 标题行按钮桥

- 左 dock 标题行"过滤"（G1 当前禁用、title="过滤（G4 接入后启用）"）：在 `layout/**` 里调用 `focusFeatureTreeFilter()`；无面板挂载时返回 `false`（可继续保持禁用态）。
- "刷新"：未提供桥；编辑器标题栏的"重新求值"按钮与 ⌘/Ctrl+Enter 已走真实 `syncWithBackend`。

### 11.6 契约/文件约束

- 未改 `types/contracts.ts`、`cadStore.ts`、`api/**`；`fillet_checks`/`degraded` 用 `StepDiagnosticExtras` 防御读取，等后端契约正式落地即可去掉防御。
- 未改 dist/`prebuilt.integrity.sha256`；未跑 cargo；未新增 npm 依赖；旧组件保留。
- `StatusKind` 若被 Lead 扩为六态，本 WP 只使用 `live/degraded/unknown`（`StatusPill` 兼容），无需改动。

---

## 12. 复跑命令（逐条可复制）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/tree src/features/editor src/features/timeline
node "$PNPM" --dir apps/workbench-ui exec vitest run
```

证据日志：`docs/evidence/gui_waves/WP-G4/logs/{tsc,vitest-g4,vitest-full,constraints}.log`。
