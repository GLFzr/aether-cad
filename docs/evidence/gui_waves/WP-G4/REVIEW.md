# WP-G4 · 特征树 / 代码编辑器 / 时间线 — 独立审查报告（REVIEW）

| 项 | 值 |
|---|---|
| 审查对象 | WP-G4 交付物（REPORT 时点工作树；现已随 Lead 集成提交为 `fb806e1`（2026-12-09 00:25），该 commit 内含 **36** 个 G4 文件，与 ② 实测一致）：`apps/workbench-ui/src/features/{tree,editor,timeline}/**` + `src/store/timelineStore.ts`；报告 `docs/evidence/gui_waves/WP-G4/REPORT.md` 仅作线索 |
| 审查者 | `rev-g4`（未参与实现；无记忆独立复核：结论只来自本机实测 + 当前工作树源码，不采信 REPORT 自述与作者日志） |
| 日期 | 2026-12-08 / 09（实测窗口 23:58–00:20 Asia/Shanghai） |
| 基线 | `master@7a9e579` + 并行波次未提交工作树（G0/G0b/G1/G2/G3/G5/G6/G7 同时在线；复核期间 Lead 于 00:02–00:10 落 `src/integration/WorkbenchRuntime.tsx` 并挂载本 WP 面板） |
| 实测环境 | Windows 11 + MSYS bash；node v24.21.0（runtimes 内置）；pnpm 11.28.5 via `pnpm.mjs`；vitest 2.1.9；`apps/workbench-ui/tsconfig.json`（项目既有 strict 配置） |
| 需求来源 | `GUI_OVERHAUL_PLAN.md` §5 G4 行 / §5.1 / §7 G-5、G-7；`gui_research/03` §4.2–§4.6；`gui_research/05` §3.3；`gui_research/01` §5.2；G0 primitives/契约；G1 `layout/panelApi.ts` |
| 交付物 | 本文件（审查期间**只写**本文件，未改任何代码、未 commit） |

---

## ① 判定

**有条件通过（Conditionally Trustworthy）**。

工程纪律与实现质量高：tsc 0 错、G4 7 文件/90 条全绿、全仓 63 文件/518 条全绿均可独立复现；树/编辑器/时间线都是 `cadStore` 的纯投影（无第二份文档状态）；R1 查看回滚、`spanLink` 双向通道、rAF 单循环、pending 动作带可见原因、零新依赖/零硬编码 hex/零外链等硬纪律全部实测成立；报告主体数字与实测基本吻合。

但在**最高风险的"回滚两种语义"**上存在 2 个 P0 级缺陷（R2 预览在真实内核路径上**必然**产生语法错误、mock 路径**不截断却显示"已重算"**；树状态投影**看不到真实的 `representation_honesty.degraded` 降级通道**，多体聚合/降级快照会显示"正常"假绿），另有 5 个 P1（UTF-8 字节 vs JS UTF-16 下标、R2 测试不可信、与 G1 抽屉 DOM 冲突、03 §4.6 失败节点缺失、live 逐键 evaluate）和若干 P2/P3。**P0-1/P0-2 关闭前不得把 G4 标为 FREEZE，也不应把 G-5/G-7 视为通过。**

> **复审状态（提交 `4f17699`，2026-12-09 00:30）**：P0-1（live 语句边界 + mock 拒绝）、P0-2（`representation_honesty.degraded`）、P1-3（testid 去重）**已关闭**；剩余阻断项为 **P1-1（UTF-8 字节下标）、P1-4（失败节点）、P1-5（live 逐键 evaluate）** 与 REPORT 口径（P2-2）。逐条状态、实测命令与残余风险见 **§⑧ 复审记录**。本报告 §①–§⑦ 保留交付态原判，不改写。
>
> **二次复审状态（提交 `1a26daf`，2026-12-09 01:55）**：P1-1 **部分关闭**——字节→字符映射本身已修好，但 `sharesStatement` 仍混用 UTF-8 字节与 JS 字符下标，发现新的"非 ASCII 文档静默多展示后续步"漏洞（详见 **§⑨**）；P1-4/P1-5 仍开放。①–⑨ 的原判定均不改写。
>
> **三次复审状态（提交 `4cb334e`，2026-12-09 02:04）**：P1-1b 已修，**P1-1 整体关闭**（矩阵复核与回归判断见 **§⑩**）；P1-4/P1-5、P2 全部仍开放。

### 判定条件（关闭后才算"可信"）

| # | 条件 | 对应问题 | 关闭节点 |
|---|---|---|---|
| C1 | R2 截断边界改为**语句边界**（按 span 定位所属 `let` 语句的 `;`/行，或按 03 §4.3 推荐"注释掉 i 之后的行"），并对"多算子管道 / 单算子 let / 多条 let"三种真实 span 各加一条端到端测试；live 用真内核复验一次 | P0-1 / P1-2 | W3 内（G6/G7 前） |
| C2 | mock 路径**不得**呈现"截断后重算"的假成功：或让 mock provider 按源码解析生成真截断链，或禁用 R2 并注明"mock 不支持预览"；同时修正 `previewActiveDetail`/`previewWindow` 文案 | P0-1 | W3 内 |
| C3 | 状态投影改读真实契约 `representation_honesty.degraded/degraded_reason`（`contract_v3.rs:384-395`、`lib.rs:641-654`），并为多体聚合 + OCCT 降级圆角各加一条"显示降级、绝不绿"的测试 | P0-2 | W3 内 |
| C4 | byte 截断前把 UTF-8 字节偏移转为 JS 字符串下标（`TextEncoder`/`TextDecoder` 或建映射表），或明确只在 ASCII 文档启用 byte 路径；补非 ASCII 用例 | P1-1 | 随 C1 |
| C5 | 与 G1 抽屉消除重复 `data-testid`（`timeline-track` / `timeline-progress`）与重复进度轨：G4 embedded 版改 id 或 G1 footer 在 G4 注册时隐藏；补一条"整壳 + Runtime"的集成测试 | P1-3 | G7 集成前 |
| C6 | 补 03 §4.6 P0 的"时间线尾部失败节点 + 回滚修复入口"（或由 Lead 明确豁免并写进 REPORT）；修 REPORT 的数字/集成配方（见 P2-2） | P1-4 / P2 | G7 验收前 |

---

## ② 实测摘要（本机重跑，不采信作者日志）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/tree src/features/editor src/features/timeline
node "$PNPM" --dir apps/workbench-ui exec vitest run
```

| 命令 | 实测（复核时） | REPORT 声称 | 结论 |
|---|---|---|---|
| `tsc --noEmit` | **exit 0，0 行输出**（23:58 与 00:18 两次；含 Lead 00:02 新增的 `src/integration/**` 挂载点） | 0 错 | ✅ 一致 |
| G4 定向 vitest | **7 files / 90 tests passed**，3.00 s（23:59 与 00:19 两次） | 7 / 90 | ✅ 完全一致 |
| 全仓 vitest | **63 files / 518 tests passed**，8.04 s（00:19） | 62 / 515（23:57 快照） | ✅ 无红；+1 文件/+3 条来自复核期间的并行波次（非 G4 失真） |

> 以上三行是**本报告判定所依据的交付态**（23:58–00:20）。00:21 之后 Lead 开始在本工作树直接修复（见 ⑦ 复核附注），其后数值不再代表交付态。

### 规模与文件数（本机 `wc -l` / `find`）

| 项 | 实测 | REPORT | 差 |
|---|---|---|---|
| 新文件数 | **36**（tree 11 + editor 9 + timeline 8 + `store/timelineStore.ts` 1 = 29 产品文件；7 个测试文件） | 37 | −1（REPORT 疑似把 `fixtures.ts` 同时算作"产品文件"与"夹具"重复计数） |
| 产品代码 | **4,347 行**（含 `fixtures.ts` 126 行；**不含夹具 4,221**） | 4,222 | +1（按"产品代码不含夹具"口径仅差 1 行，可接受） |
| 测试代码 | **1,285 行** | 1,285 | ✅ |
| 测试条数 | **90**（grep `it(`/`test(` 与 vitest 输出双证） | 90 | ✅ |

> REPORT §1.1/§1.3 的分文件行数有 7 处已过期：`FeatureTreePanel.tsx` 332→**350**、`TreeToolbar.tsx` 144→**149**、`filterApi.ts` 55→**56**、`tree/index.ts` 52→**51**、`TimelineTrack.tsx` 105→**104**、`commandHost.ts` 38→**28**、`timeline/index.ts` 34→**33**；测试文件 `FeatureTreePanel.test.tsx` 274→**288**、`TimelineDrawer.test.tsx` 195→**206**。属 P3 记账问题。

### 纪律核查（本机 grep，非作者日志）

| 检查 | 结果 |
|---|---|
| 新增依赖 / `package.json` / `pnpm-lock.yaml` | `git status` **空**；G4 import 仅 react/lucide-react/zustand + G0 primitives ✅ |
| Monaco / CodeMirror / Prism 真实 import | **0**（仅注释里提到"不能用"） ✅ |
| G4 源码硬编码 hex | **0** ✅（颜色全部走 `text-status-*` / `text-ink-*` token 类） |
| G4 源码外链 `http(s)://` | **0** ✅ |
| G4 作用域 tracked 修改 | `src/features/**` 全部 `??` 未跟踪；被修改的 tracked 文件（`App.tsx`/`contracts.ts`/`StatusPill.tsx`/`i18n/*` 等）经 diff 内容核对属于 **G1/G2 与 G0 六态补丁**（StatusPill 的 `library-only`/`absent` 改动即 G0 REVIEW P1-5 整改），**未发现任何 G4 符号/文案** ✅ |
| 旧组件 | `components/AstCodeEditor.tsx`、`components/ConstructiveTimeline.tsx` **保留且 git 未修改** ✅ |
| dist / `prebuilt.integrity.sha256` | G4 未触碰；复核时它们已被 **Lead 的 G7 集成**在 00:04 重建（与 G4 无关）。注意 `dist` 00:04 早于 `WorkbenchRuntime.tsx` 00:10 的改动 → 当前 dist 未包含最终集成（G7 需重跑 pipeline） |
| 白名单 | 36 个新文件全部在 `features/{tree,editor,timeline}/**` + `store/timelineStore.ts` + `docs/evidence/gui_waves/WP-G4/**` 内 ✅ |

---

## ③ 八维度结论与证据

### 维度 1 · 回滚两种语义（最高风险）— **不通过**

**R1 查看回滚：通过。**
`useFeatureTree.activateStep` 只做 `setActiveStepIndex(index)` + `focusSpan(span)` + 可选回调（`useFeatureTree.ts:194-209`），不写文档、不调内核；G3 `Viewport3D` 订阅 `activeStepIndex` 并在步进时拉 `/api/snapshot/:i/binary`（`features/viewport/Viewport3D.tsx:100-101,406`），R1 视觉链路真实闭环。行弱化、回滚点内联、`role=slider` + ←/→/Home/End（`RollbackBar.tsx:107-133,147-186`）均有实现与测试（`FeatureTreePanel.test.tsx:108-119`）。

**R2 预览回滚：不通过（P0-1）。机制与保护都在，但"真实重算"的前提——截断文本可解析——不成立；mock 下则直接是假成功。**

1. **live（真内核）路径必然语法错误。** 快照的 `source_span` 不是"整条语句"，而是**单个算子调用**的 span：
   - `parser.rs:754-771` `parse_pipeline_call` 的 span 从算子名开始、到参数右括号（最后一个 token）结束，**不含 `;`、不含后续 `|>`**；
   - `parser.rs:368-378` `let` 语句在管道结束后**强制要求 `;`**（`expect_kind(TokenKind::Semi)`）；
   - `evaluator.rs:435` 把 `call.span` 原样写进 `snapshot.source_span`。
   G4 的 `truncateSourceAtStep` 对 byte 路径直接 `source.slice(0, step.source_span.end_byte)`（`tree/model.ts:396-437`），`startPreview` 把它送 `syncWithBackend`（`useFeatureTree.ts:229-253`）。因此对典型 AetherScript（含 demo 源本身的多行管道 `let valve_housing = box(...) |> drill_hole(...) |>`）截断结果一定是 `let x = box(...)`（缺 `;`、缺后续管道）→ 内核 422。**对任意 step（预览只允许非末步）都成立**，即 live 下 R2 预览 100% 失败；报告 §3 只写"同一行多语句时可能产生语法错误"，**严重低报了限制**。
2. **mock（产品离线构建的默认路径）是假成功。** mock `syncWithBackend` 只 `parseMockParams(source)` + `buildMockSnapshots(parameters)`（`store/cadStore.ts:428-443`），而 `buildMockSnapshots` **与源码无关、恒返回固定 4 条快照**（`providers/aerospaceValveMockProvider.ts:117-129`，spans 0/行号 13–16）。所以预览"成功"后快照链**没有被截断**，`activeStepIndex` 被设为 index，UI 却显示：
   - `labels.ts:52-53` "内核已按第 {target} 步截断源码重算（{method}截断）· 编辑框仍是完整原文"；
   - `labels.ts:63` "预览期间：树与视口显示截断后的快照链"；
   - `FeatureTreePanel.tsx:288-316` 的橙色横幅 `preview-active`。
   这与事实不符（mock 无内核、链未变），是 G-7"无新增假按钮/假成功"的**诚实性缺陷**，且发生在默认产品构建里。
3. **正向核对（真实成立）：** 文档 `sourceCode` 从不被写（`cadStore.ts:424-480` live 路径只写 steps/parameters；mock 路径也不写 sourceCode）✅；退出预览恢复备份（steps/parameters/activeStepIndex/backendStatus/pending/lastError/geometryRevision/mesh 字段，`useFeatureTree.ts:128-160,289-297`）✅；失败保留原链且 `role=alert` 显示内核原文（`useFeatureTree.ts:263-273`、`FeatureTreePanel.tsx:319-335`）✅；空截断/`removedCharacters<=0` 拒绝（`useFeatureTree.ts:230-244`）✅；预览期间源码变化→按快照链 identity 判定并恢复+`stale` 提示（`useFeatureTree.ts:299-311`）✅；面板卸载恢复（`useFeatureTree.ts:313-323`）✅；末步禁用+可见原因（`useFeatureTree.ts:211-218`）✅。
4. **测试不可信（P1-2）：** `FeatureTreePanel.test.tsx:151-189` 把 `syncWithBackend` 换成 stub，且 fixture 的 span 是**整行**（`tree/fixtures.ts:22-44` `lineEndByte`，包含 `;`），因此恰好绕开了真实的"call-span 不含 `;`"语义。测试证明的是 hook 接线，不是"真实重算"。
5. **R2 的内核副作用未披露（集成风险）：** live 预览走的仍是 `POST /api/evaluate`，后端把它当 `aether_apply_code_patch` 执行——成功时**替换内核工作区**（source/snapshots/last_final_handle），失败时(422) **清空**内核工作区（`crates/aether-app/src/server.rs:76-87`）。"退出预览"只恢复前端 store，不恢复内核工作区。报告 §3 的 R3 行暗示"只有 R3 会改变内核工作区活动实体/句柄"，**R2 同样会**：退出后 `/api/export/*` 会导出截断模型（或 422 后直接没有模型直到重新求值）。UI 横幅只说"未修改文档"（文档确实没改），但没告诉用户内核工作区已被替换/清空。

> 补充：byte/line 双路径本身设计合理（`model.ts:396-437`），行后备对 mock 伪造 span（`end_byte=0`）的识别也正确，且有拒绝空截断的保护；缺陷在"span 边界语义"这一层，不在保护层。

### 维度 2 · 数据映射 — **有条件通过**（1 个 P0 假绿 + 2 个 P2）

- **正文字段全部真来自 `steps[]`：** `op_kind`/`feature_name`/`source_span.start_line,end_line`/`volume_delta_mm3`/`is_watertight`/`healing_warning`/`execution_time_ms` 均直接投影（`tree/model.ts:280-314`），无二次推算；**体积增量走 `NumberFormatSpec`**：`VOLUME_DELTA_SPEC`（`cm³`, factor 0.001, precision 2, trim, showSign, spaceBeforeUnit；`model.ts:111-126`）+ G0 `formatNumber`（`components/primitives/format.ts:83-97`，非有限值→`—`）✅。
- **24 个 `op_kind` 全覆盖、零发明：** `OP_KIND_META` 的 24 个键与 Rust `ConstructiveOpKind` 枚举逐字一致（`model.ts:68-93` vs `crates/aether-contracts/src/lib.rs:372-426`，无 `rename_all`，serde 即 PascalCase）；未知 op_kind 降级为中性 Box + 原字符串（`model.ts:96-100`）✅。
- **P0-2（假绿）：状态投影只读两个不存在/防御字段，漏掉真实降级通道。** `resolveStepStatus`（`model.ts:138-203`）的优先级是 `fillet_checks.status` → `healing_warning` → **`step.degraded === true`** → `live`。问题：
  - `ConstructiveStepSnapshot` **没有**顶层 `degraded`/`degraded_reason`/`fillet_checks` 字段；真实契约是 `representation_honesty: Option<RepresentationHonesty>`，其中 `degraded: bool` + `degraded_reason: Option<String>`（`crates/aether-contracts/src/lib.rs:641-654`、`crates/aether-contracts/src/contract_v3.rs:384-395`；字段名冻结为 `"representation_honesty"`）。
  - 后端每条真实快照都填该字段（`aether-kernel/src/tessellator.rs:1487`、`aether-kernel-occt/src/mesh.rs:243`），多体聚合快照显式 `RepresentationHonesty::degraded(...)`（`aether-lang/src/evaluator.rs:766-800`）并由 `/api/evaluate` 追加进响应（`server.rs:93-101`）。
  - 结果：**多体聚合、OCCT 降级圆角、faceted B-Rep 等真实降级步骤在树里显示"正常/live"（绿色）**，违反"degraded 绝不绿 / unknown 绝不绿"的诚实红线（03 §6.2、G-7）与报告 §2 自己写的"多体聚合等降级快照 → 降级"。REPORT §11.6 还称"等后端契约正式落地即可去掉防御"——**该契约 v3.7/D17 早已落地**，说法不成立；`fillet_checks` 实际属于 MCP `aether_audit_geometry_health` 的响应（`aether-mcp/src/introspection.rs:105`），不是快照字段，该防御分支是死代码。
- **P2：** ①`Transform`/`SurfacePrimitive` 两个枚举把 `mirror/translate/rotate/scale`、`sphere/cone/torus` 收敛成"变换/曲面基元"，树上只能靠 `feature_name` 区分（可接受，但建议 tooltip 追加具体算子）；②`watertight: step.is_watertight !== false` 把缺失当 `true`（契约要求必填，无实害）；③体积单位选 cm³ 而非 03 §4.2 示例的 `−12.4k`，口径自洽但未在 REPORT 里与 03 的差异对齐。

### 维度 3 · 编辑器 — **有条件通过**（1 个 P2 发明算子 + 2 个 P2 缺项；核心全部成立）

- **自研 tokenizer、真实 DSL 覆盖：** 关键字 `let/param/sketch/surface/part/mate`（`syntax.ts:55-62`，对应 `parser.rs:131-415`）、注解、30 个算子、6 个别名、14 个选择器谓词、3 个选择器函数、8 个单位、轴/数字/字符串/注释（`syntax.ts:76-162`）。**但 30 个"canonical"里 `sweep_profile` 是发明的**（P2-1）：它是 `GeometryKernelTrait` 的方法名/错误提示里的 API（`crates/aether-lang/src/evaluator.rs:2653,3058`），**不是 DSL 算子**；evaluator 的算子 match 臂共 **29 canonical + 6 alias + 4 显式拒绝**（`evaluator.rs:2586-3048`），`05 §3.3` 表格也是 **29 行**（"30 名"是文档标题口径错误）。用户输入 `sweep_profile(...)` 会被高亮成合法算子，内核实际回 `Unsupported AetherScript pipeline operation 'sweep_profile'`——正是"不许发明算子"要避免的误导；`syntax.test.ts:58-65` 断言 `DSL_OPERATORS.length===30` 只是把同一个错误索引固化了。`sweep_profile` 之外无漏项、也无多算（`sheetmetal_flange` 等 4 个显式拒绝算子未着色，合理）。
- **`tokensToText===source` 成立：** 逐字节覆盖由 `tokenize` 的确定性消费保证（`syntax.ts:224-369`，非法字符/未闭合字符串都有 token），`syntax.test.ts:90-105` 对乱码/空串/未闭合输入断言全覆盖且不抛 ✅。
- **错误定位只依赖内核文本且如实说明：** `diagnostics.ts:43-84` 只认 5 类显式格式，解析不到返回 null（不画标记）；`CodeEditorPanel.tsx:100-110` 明写"错误位置来自内核报错文本（唯一诊断来源）"、`labels.ts:18-21`；内核 parser 的错误格式确实是 `"Syntax error at {}:{}: ..."`（`crates/aether-lang/src/parser.rs:23-27`），格式假设有真实依据 ✅。超界行号钳制到最后一行、tooltip 保留原文（`diagnostics.ts:86-97`）✅。
- **受控于 store、无第二份状态：** textarea `value={editor.sourceCode}`（`CodeEditorPanel.tsx:175-194`），`handleChange` → `cadStore.setSourceCode`（`useEditorState.ts:260-265`），本地只保留光标/高亮/滚动瞬态；`CodeEditorPanel.test.tsx:58-68` 用外部 `setState({sourceCode})` 证明即时镜像 ✅。
- **Tab / ⇧Tab / ⌘Enter：** `useEditorState.ts:267-288`（Tab 插入 2 空格并 `pendingCaretRef` 恢复光标，⇧Tab 去一层缩进，⌘/Ctrl+Enter → `syncWithBackend()`），测试 `CodeEditorPanel.test.tsx:81-119` ✅。
- **P2 缺项：** ①03 §4.5 要求的"gutter 显示 ④⑤"（一行多特征）未实现，`EditorGutter.tsx:48-85` 只有行号；②"悬停特征行→编辑器波浪线"未实现（REPORT §10.6 已如实列为 P2）✅口径诚实。

### 维度 4 · `spanLink` 冻结 API — **通过**

- 签名/语义与 REPORT §4 完全一致，`focusSpan/subscribeSpanFocus/getSpanFocus/clearSpanFocus/publishCursorLine/subscribeCursorLine/getCursorLine/FOCUS_HIGHLIGHT_MS` 均在（`spanLink.ts:33-166`）；`nonce` 每次自增、span 规范化（行≥1、start/end 排序、保留字节/列），模块级无 React/store 依赖。
- **订阅生命周期无泄漏：** 两个订阅方都以 `useEffect` cleanup 退订（`useFeatureTree.ts:182-183`、`useEditorState.ts:219-245`）；监听集合是 `Set`，退订即删；异常订阅者被逐个 try/catch 隔离（`spanLink.ts:62-85`）。
- **树↔编辑器双向真的接上（不是只有 API）：** 树行点击 → `activateStep` → `setActiveStepIndex` + `focusSpan`（`useFeatureTree.ts:194-209`）→ 编辑器订阅后滚动 + 1.5 s 高亮（`useEditorState.ts:219-233`）；编辑器 `select/keyup/click/focus` → `publishCursorLine(line)`（`useEditorState.ts:206-216`）→ 树 `subscribeCursorLine` → `stepIndexForLine` 按 span 归属高亮（`useFeatureTree.ts:182-183`、`model.ts:257-277`）。两段都有测试（`FeatureTreePanel.test.tsx:87-106`、`CodeEditorPanel.test.tsx:147-176`）。
- 视口侧：G3 直接订阅 `cadStore.activeStepIndex/growthProgress`，本 WP 不 import 视口（`grep` 0 命中）✅；`subscribeSpanFocus` 暂无外部消费者（Lead 可按需接）。

### 维度 5 · 时间线 — **通过**（2 个 P3 口径问题）

- **rAF 单循环、非 setInterval：** `usePlaybackLoop.ts:68-107` 一个 `requestAnimationFrame` 自链 + `cancelAnimationFrame` 清理；全 WP 无 `setInterval`（grep 仅注释）✅。帧差 `clamp(0, PLAYBACK_MAX_FRAME_MS=200)`（:87-88）、纯函数积分器 `advancePlayback`（:35-62，进位/回绕/零步）可单测。
- **假 timers 测试可信：** `usePlaybackLoop.test.tsx:99-161` 用 `vi.useFakeTimers({toFake:[…requestAnimationFrame…performance…]})` + `vi.advanceTimersToNextFrame()`；实测断言与积分器数值吻合（20 帧×16ms→growth>0.2；80 帧→跨步；从末步回绕到 0；暂停/空步不动）——不是"假绿"。
- **速度/步进/折叠/键盘：** 0.5/1/1.5/2×（`usePlaybackLoop.ts:24`，循环每帧读 store 速度，不重置进度）；◀/▶ 端点禁用（`PlaybackControls.tsx:72-98`）；88→22 px 折叠 + localStorage 记忆（`timelineStore.ts:18-61`、`TimelineDrawer.tsx:163-194`）；window 单监听 + editable/button/modifier 守卫（`TimelineDrawer.tsx:78-124`）；G2 `KEY_BINDINGS`（`shortcuts/keys.ts:359` 起全表）确实无 Space/Home/End/←→ 绑定，无冲突 ✅。
- **"基于快照的 UI 动画"诚实标注存在：** 展开态可见 `timeline-honesty-note`（`PlaybackControls.tsx:107-115`）+ tooltip 明写"内核没有实时 4D 播放通道"（`labels.ts:27-29`）✅；embedded/compact 变体只保留 title（可接受）。
- P3 口径：①`usePlaybackLoop.ts:73-78` 只在 effect 启动时检查"无步→关 isPlaying"，**播放中 steps 变空不会停**（rAF 空转、isPlaying 仍 true），REPORT §7 "循环会把 isPlaying 关掉"只对启动时成立；②空轨道计数显示"第 1 / 0 步"（`labels.ts:24` + `PlaybackControls.tsx:104`），应显示 0/0。

### 维度 6 · Pending 诚实性 — **有条件通过**（P0-1 的 mock 假成功属本维度违规，其余通过）

- **增/删/重命名/抑制一律 pending+原因：** 4 个 `IconButton disabled + title="需 G4b/后端支持…"`（`TreeToolbar.tsx:31-37,125-137`），工具条常驻只读说明 `只读 · 编辑需 G4b`（:140-146），空态两个按钮分别 `disabled + VITE_USE_MOCK/G6` 原因（`FeatureTreePanel.tsx:114-135`）；**全 WP 无 `addFeature/removeFeature/updateFeature` 调用**（grep 仅 labels 字符串），没有任何"只改前端数组"的旧路径 ✅。
- **按步导出 pending：** 按钮 `disabled` + title + `aria-describedby` 明写"无按快照步导出端点…不伪造文件"（`PlaybackControls.tsx:141-159`、`timeline/labels.ts:30-33`），测试 `TimelineDrawer.test.tsx:124-131` ✅。
- **编辑器的编辑动作都是真事务：** 只有 `setSourceCode`（真文档变更）与 `syncWithBackend`（真求值），TAB/⌘Enter 无假保存 ✅。
- **违规点即 P0-1(2)：** mock 预览把"未发生的截断重算"呈现为 `active` 成功态，属于本维度要禁止的"假装成功"；同时 live 失败预览会清空内核工作区而 UI 未提示（P0-1(5)）。

### 维度 7 · 纪律 — **通过**

- 零新依赖、零硬编码 hex、零外链、未改既有 tracked 文件（G4 侧）、未删旧组件、dist 未由 G4 触碰、白名单 36/36 命中——全部见 ②"纪律核查"表（含 tracked 修改的归属核对：`StatusPill`/`contracts`/`i18n` 的改动是 G0 六态补丁，diff 里无任何 G4 符号）✅。
- 说明：复核窗口内 `dist` + `prebuilt.integrity.sha256` 被 **Lead G7** 重建（00:04），不属于 G4；但该 dist 早于 00:10 的 `WorkbenchRuntime.tsx` 改动，G7 需重跑。

### 维度 8 · 报告准确性 — **有条件通过**

- **准确的部分：** 90 条/1,285 行测试行数与实测一致；tsc/全仓绿灯方向一致（62/515 是 23:57 快照，复核时 63/518 无红）；R1/R2 区分、spanLink API、诊断诚实口径、pending 清单、纪律声明均与代码相符。
- **P2-2 不准确/过期：** ①"37 个新文件"实为 36；②§1.1/§1.3 有 7 处行数过期（见 ②）；③R2 限制严重低报（只说"同一行多语句"，实际"call span 不含 `;`"使 live 必失败，见 P0-1）；④§2 声称 `degraded` 防御读取能让多体聚合显示"降级"、§11.6 说"等后端契约落地"——与真实 `representation_honesty` 契约不符（P0-2）；⑤§11.2 的注册配方**不可编译/不可用**：`PanelRegistration.title` 是必填（`layout/panelApi.ts:42-44`），示例的两项省略了 `title`；`icon:"History"`/`"Braces"` 不在 G1 `iconRegistry`（未注册→渲染空图标）；`titleKey:"panel.timelineTitle"` 不在 G0 i18n 词典（只在 G1 `shellStrings`，经 `useT` 查不到）。实际 Lead 用了另一套合法 id/title/icon（`integration/WorkbenchRuntime.tsx:72-99`），未受影响，但报告配方会误导后续维护者。
- **未覆盖项未全部如实声明：** 03 §4.6 P0"失败区间节点 + 一键回滚修复"、03 §4.4"按 op_kind 家族分组带"、03 §4.5"gutter ④⑤"、plan G4 行的"失败标红/抑制/重命名"范围差异——REPORT §10 未逐条列出（抑制/重命名以 10.1 列出，失败节点/分组/gutter 未列）。按 03 §4.4/§4.6 这两项属于 03 的 P0/P2 设计项，至少应显式标"未覆盖"。

---

## ④ P0 / P1 / P2

### P0（关闭前不得 FREEZE / 不得把 G-5、G-7 标绿）

| # | 问题 | 证据 | 修复方向 |
|---|---|---|---|
| **P0-1** | **R2 回滚预览不成立。** live：截断点=`单算子调用 span.end_byte`（不含 `;`/后续 `|>`），解析必失败（422）；mock：`buildMockSnapshots` 与源码无关、恒 4 条，链未被截断却显示"内核已按第 i 步截断源码重算"/"树显示截断后快照链"（假成功）。另：live 预览会替换/清空内核工作区，退出只恢复前端，未披露 | `crates/aether-lang/src/parser.rs:754-771,368-378`；`crates/aether-lang/src/evaluator.rs:435`；`features/tree/model.ts:396-437`；`features/tree/useFeatureTree.ts:220-287`；`store/cadStore.ts:428-443`；`providers/aerospaceValveMockProvider.ts:117-129`；`features/tree/labels.ts:52-53,63`；`crates/aether-app/src/server.rs:76-87`；测试 `FeatureTreePanel.test.tsx:151-189`（stub sync + 整行 span） | C1+C2 |
| **P0-2** | **降级状态假绿。** 状态投影读不存在的顶层 `degraded`/`fillet_checks`，漏掉真实 `representation_honesty.degraded`；多体聚合/OCCT 降级圆角在树里显示"正常" | `features/tree/model.ts:138-203`；`crates/aether-contracts/src/lib.rs:641-654`；`contract_v3.rs:384-395`；`aether-kernel/src/tessellator.rs:1487`；`aether-kernel-occt/src/mesh.rs:243`；`aether-lang/src/evaluator.rs:766-800`；`aether-app/src/server.rs:93-101` | C3 |

### P1

| # | 问题 | 证据 |
|---|---|---|
| P1-1 | byte 跨度按 **UTF-8 字节**生成，前端当 **UTF-16 下标**用：`source.slice(0,endByte)` 在含中文（注释/标签）的源上会多切或少判；`endByte<=source.length` 的门槛也用错单位 | `crates/aether-lang/src/lexer.rs:42,85-110`（as_bytes + `src[start_byte..i]`）；`features/tree/model.ts:407-422` |
| P1-2 | R2 测试不可信：stub 掉 `syncWithBackend`、fixture span 是整行（含 `;`），恰好掩盖真实 call-span 语义；"真实重算"没有一条测试/联调证据 | `FeatureTreePanel.test.tsx:151-189`；`features/tree/fixtures.ts:22-44` |
| P1-3 | 集成后与 G1 抽屉 DOM 冲突：展开态同时存在 G1 footer `StepRail`（`data-testid=timeline-track/timeline-progress`）与 G4 embedded 轨道/滑杆 → 重复 testid + 两条进度轨；`getByTestId` 会歧义（G1 `AppShell.test.tsx:216` 目前因测试未挂 Runtime 而侥幸绿） | `layout/TimelineDrawer.tsx:46,57`；`features/timeline/TimelineTrack.tsx:49,60`；`features/timeline/PlaybackControls.tsx:120`；`integration/WorkbenchRuntime.tsx:93-99` |
| P1-4 | 03 §4.6 P0 的"失败特征标在时间线尾部 + 提供回滚修复入口"未实现，也未在 REPORT 未覆盖清单里（plan G4 行明确写"失败标红"；当前只有编辑器按内核文本画行标记） | `docs/evidence/gui_research/03_industrial_cad_ux_patterns.md:404-436`；`features/tree/model.ts`（无失败节点）、`features/timeline/*`（无失败 chip） |
| P1-5 | live 模式编辑器**逐键**触发 `POST /api/evaluate`（`setSourceCode` 在 live 下立即 `syncWithBackend`），无 debounce/AbortSignal/请求序号，违反 plan §5.1 #6；中文输入/长文档会打满内核 | `features/editor/useEditorState.ts:260-265`；`store/cadStore.ts:304-307`；`GUI_OVERHAUL_PLAN.md:140` |

### P2

| # | 问题 | 证据 |
|---|---|---|
| P2-1 | tokenizer 发明第 30 个"canonical 算子" `sweep_profile`（内核 kernel 方法/错误提示，不是 DSL 算子）；`05 §3.3` 实为 29 行算子表 | `features/editor/syntax.ts:76-108`；`syntax.test.ts:58-65`；`crates/aether-lang/src/evaluator.rs:2653,3058`；`docs/evidence/gui_research/05_kernel_capability_matrix.md:184-239` |
| P2-2 | REPORT 数字/配方错误：37→36 文件；7 处行数过期；R2 限制低报；多体聚合降级 claim 与实现不符；§11.2 注册示例缺必填 `title`、用未注册 icon 名、引不存在 i18n key | REPORT §1.1/§1.3/§2/§3/§11.2/§11.6；`layout/panelApi.ts:42-44`；`layout/iconRegistry.ts`（无 History/Braces）；`i18n/zh-CN.ts`（无 `panel.timelineTitle`） |
| P2-3 | 03 设计要求缺项未声明：§4.4 op_kind 家族分组带（只有静态"基准/原点"组）、§4.5 gutter ④⑤、§4.3 回滚后 45% 不透明度（实现为 55%） | `FeatureTreePanel.tsx:160-191`（仅基准组）；`EditorGutter.tsx:48-85`；`TreeRow.tsx:64`；`03…md:354-403` |
| P2-4 | 树↔编辑器同槽=Tabs（Lead 实际注册 left 两个面板），联动不可同时观察：1.5 s 高亮在隐藏 tab 里过期；03 §4.5 的并排联动体验不成立 | `integration/WorkbenchRuntime.tsx:72-88`；`layout/PanelHost.tsx:119-145`；`features/editor/useEditorState.ts:228-231` |
| P2-5 | mock 预览失败/成功路径都不恢复 `backendStatus`（失败时停在 `error`），影响顶栏/其它面板状态 | `useFeatureTree.ts:263-273`；`store/cadStore.ts:473-479` |

### P3

`未结算`（toolbar 汇总）与 `不可核验（UNKNOWN）`（pill）术语不一致（`tree/labels.ts:71` vs `model.ts:163`）；空轨道"第 1 / 0 步"；播放中 steps 清空不停 isPlaying（`usePlaybackLoop.ts:71-78`）；Tab 独占焦点无 Esc 逃逸（`useEditorState.ts:267-280`）；编辑器滚动到行未扣 `p-2` 8px 内边距（`useEditorState.ts:197-204`）。

---

## ⑤ 集成风险

**G1（panel 注册）**
1. Lead 已在 `integration/WorkbenchRuntime.tsx:72-99` 注册 `left/feature-tree`、`left/code-editor`、`right/inspector`、`bottom/timeline`（title/icon 合法），G4 三块面板**已进入产品**（`main.tsx:20` 挂载 WorkbenchRuntime）。因此 P1-3 的重复 testid/双进度轨是**真实产品态**，会在 G7 的整壳 DOM 断言/按钮走查时暴露；建议 G4 embedded 版换 testid（如 `timeline-slot-track/-progress`），或 G1 footer 在 G4 注册时不渲染 StepRail。
2. 左 dock 把树与编辑器做成 **Tabs**（2+ panels → G0 Tabs，`layout/PanelHost.tsx:119-145`；`TabPanel` 只 `hidden` 不卸载，故 spanLink 仍工作），但 03 §4.5 的"左树/编辑器并排联动"体验不成立（1.5 s 高亮在隐藏 tab 中过期，P2-4）。建议编辑器中/右区或左 dock 加宽分栏；至少 REPORT 应说明此集成取舍。
3. G1 标题行"过滤"按钮仍 `disabled`（`layout/PanelHost.tsx:238-250`），G4 的 `focusFeatureTreeFilter()` 桥无人调用——与 REPORT §10.10 一致（Lead 待接）；`tree.focus` 命令由 Lead 的 host 接成"展开左 dock + 切到 feature-tree tab"，不是 G4 的 filter 聚焦（可接受，但两处语义要对齐）。
4. G4 报告 §11.2 的注册配方不可直接采用（P2-2⑤），后续其它入口二次注册时请用 Lead 的合法形态。

**G2（命令宿主）**
- `timelineCommandApi` 形状与 G2 `TimelineCommandApi`（`commands/host.ts:73-77`）一致，但**不要**在 G1 外壳下注册它（会切 G4 独立抽屉的 store，而外壳读 `useUiStore.bottomCollapsed`）；Lead 实际注册的是 `{toggleDrawer: useUiStore.toggleTimeline}`（`WorkbenchRuntime.tsx:127`），正确。G4 REPORT §11.4 的说法成立。
- `edit.deleteFeature` / `selection.rollbackToSelectedStep` / `history.*` / `tree.focus` 的 host 仍由 G2 以 `hostRequirement("G4", …)` 诚实 pending（`commands/catalog.ts:453,594,611,630,651,1140`），G4 未注册 `selection`/`history` —— 与 REPORT §10.9 一致；`tree.focus` 已被 Lead 的 host 满足（非 G4 提供），文档需更新。
- 无 Space/Home/End/←→ 键位冲突（G2 `KEY_BINDINGS` 全表核对），时间线 window 监听与 G2 快捷键不打架。

**G3（视口联动）**
- 自动联动成立：`Viewport3D` 订阅 `activeStepIndex/growthProgress`，并在切换步时拉 `/api/snapshot/:i/binary`（`features/viewport/Viewport3D.tsx:100-101,406`）；R1/时间线 chip/rAF 播放天然反映到视口，无需接线 ✅。
- 风险点：R2 预览 live 会覆盖/清空内核工作区（P0-1(5)），退出后视口显示前端恢复的旧快照，但内核工作区已不可用（导出/图纸会 409/501，直到再次 evaluate）；G6/G7 做导出面板联调时务必先重新求值。
- `restoreSnapshotBackup` 连 `geometryRevision`/`activeDecodedMesh` 一起回滚（`useFeatureTree.ts:146-160`），但与 G3 的 mesh 请求序号/缓存交互未在真实浏览器验证（单测 jsdom 无 mesh）——建议 G7 走一次 live 内核的"预览→退出→视口正确"手工走查。

---

## ⑥ 结论

WP-G4 的**结构、纪律与诚实性意识**明显高于该阶段平均：三块界面都围绕"快照链 ↔ 文本 DSL"这一产品本体，没有第二份文档状态；R1、spanLink、rAF、pending 动作、空态/错误态的口径基本可信；测试与纪律核查可复现。审查推翻的只有两处"自述"：**R2 预览的"真实重算"实际上既不能在真内核上生成可解析的截断程序（live 必 422），又在 mock 下把"没截断"显示成"已截断重算"；树的四态状态把真实降级通道读错，降级步骤会显示绿色"正常"。** 这两点分别踩中本 WP 最高风险项与 G-7 诚实红线，必须在 FREEZE/G7 之前按 C1–C6 关闭；其余 P1/P2 属集成与记账问题，可在同一轮补丁解决。

关闭 C1–C6 后，本 WP 可升级为"可信"。

---

## ⑦ 审查窗口内的并行修复（复核附注；本节记录的修复已随 `4f17699` 提交，复审结论见 §⑧）

本报告的判定针对 23:57 REPORT 对应的交付内容（该内容已于 00:25 随 Lead 集成提交 `fb806e1`，其中 G4 文件 36 个）。复核收尾时（00:21–00:29）Lead 正在**同一工作树、未提交**地做定向修复，改动直接对应本报告 P0-1/P0-2，记录如下（均以我实测的当前文件为准）：

| 修复点 | 当前改动（未提交） | 我的复核 |
|---|---|---|
| P0-2 降级通道 | `features/tree/model.ts` `resolveStepStatus` 新增读取 `representation_honesty.degraded/degraded_reason`（工作树 diff，约 :179-205），注释自述"G4 review P0-2"；`model.test.ts` 新增"reports the kernel representation_honesty.degraded channel as degraded, never live" | 代码方向正确、**已有单条单测**；仍缺"多体聚合真实响应 / OCCT 降级圆角"的集成级用例，C3 可降为"待集成验证" |
| P0-1 live 截断边界 | `features/tree/model.ts` `truncateSourceAtStep` 改为"切到所属语句 `;`；若同一语句还有后续 step 则返回 null 拒绝"（约 :419-444），并把"无法定位"换成"多算子管道暂不支持逐步预览"（`useFeatureTree.ts:243-250`）；`model.test.ts` 新增两条边界测试（切到语句 `;` / 同管道拒绝） | 方向正确、单测覆盖；**仍未解决 UTF-8 字节 vs JS 下标（P1-1）**，且没有 live 内核端到端证据；C1 的 live 部分保持开放 |
| P0-1 mock 假成功 | `features/tree/useFeatureTree.ts:229-240` 新增 `state.mockMode` 直接拒绝并提示"离线模拟数据不支持回滚预览；连接内核后可用" | 关闭"mock 假成功"的诚实性缺陷（C2 方向正确）；但**无 mock 拒绝路径的组件测试**，`labels.ts:52-53/63` 旧文案仍在（live 成功路径下才准确） |
| 回归状态 | 00:28:32 曾实测 **1 failed / 92 passed（93）**（修复中间态）；00:30:13 复跑：`tsc --noEmit` **0 错**，G4 套件 **93/93 全绿** | 修复已绿，但**仍未提交**；全仓回归与 live 联调未做 |

结论（§⑦ 记录时点）：Lead 的修复方向与本报告 P0 一致；其后已随 `4f17699` 提交，逐条复审见下。

---

## ⑧ 复审记录（整改提交 `4f17699` · 2026-12-09 00:31–00:37 实测）

- 复审对象：`4f17699`（父 `fb806e1`）。改动面：`features/tree/model.ts`、`features/tree/useFeatureTree.ts`、`features/timeline/{TimelineTrack,PlaybackControls}.tsx` 及其测试、`dist`/`prebuilt.integrity.sha256`/release exe；`docs/GUI_OVERHAUL_REPORT.md`。**WP-G4 的 REPORT 未更新**（仍为 37 文件 / 4,222 行 / 90 条 / 62·515 口径）。
- 本节**只追加关闭状态与残余项**，§①–§⑦ 的原判定不推翻（原判定针对 `fb806e1` 交付态，仍然成立）。

### ⑧.1 实测命令与输出（本机复跑）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"          # cargo 不在默认 bash PATH，需显式加
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
# → 0 行输出，exit 0（00:31）

node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/tree
# → 2 files / 37 tests passed（model.test 20 + FeatureTreePanel.test 17；00:31）

node "$PNPM" --dir apps/workbench-ui exec vitest run
# → 64 files / 525 tests passed，8.34 s，exit 0（00:31）

cargo test -p aether-app --test wp_i5_offline_ui
# → 8 passed / 0 failed（00:35；含 dist 指纹匹配、integrity 清单绑定、离线运行）。
#   注：本机 shell 的 OCCT_ROOT 未设，编译期 warning "NURBS bridge is not built"，与 UI/该测试无关。
```

| 项 | 实测 | Lead 声称 | 结论 |
|---|---|---|---|
| `tsc` | 0 错 | 0 错 | ✅ |
| `src/features/tree` | **37/37** | 37 条 | ✅ |
| 全仓 vitest | **64 文件 / 525 条全绿** | 525/525 | ✅ |
| `wp_i5_offline_ui` | **8/8** | 8/8 | ✅ |
| dist / 清单 / exe 重建 | `dist/index.html`+assets 与 `prebuilt.integrity.sha256` 00:29:38、`target/release/aether-app.exe` 00:29:46；commit 00:30:07 | 已重建 | ✅（wp_i5 的指纹/清单断言通过，证明重建一致） |

> 复核前的 `7 files / 90 条`、`63 files / 518 条`（§②）是交付态读数；整改后 G4 测试增至 93 条（tree 37 + editor 33 + timeline 23），全仓 525 条。

### ⑧.2 P0 / P1 逐条关闭状态

| 编号 | 问题 | 状态 | 复核证据 |
|---|---|---|---|
| **P0-1a** | live R2 截断点落在算子调用 span（缺 `;`/管道）→ 必 422 | **关闭（有条件）** | `model.ts::truncateSourceAtStep` 新增语句边界：call span 头不以 `;` 结尾时向后 `indexOf(";")`（>2000 字符放弃）；同语句仍有后续 step → 返回 null 拒绝；`useFeatureTree.ts:243-250` 给出"多算子管道暂不支持逐步预览截断"。详见 ⑧.3 三类 span 复核。残余：P1-1（编码）、`;` 扫描的注释边界、无 live e2e |
| **P0-1b** | mock 预览假成功（链不截断却显示已重算） | **关闭** | `useFeatureTree.ts:229-240` 在 `state.mockMode` 时直接 `setPreview({status:"error", message:"离线模拟数据不支持回滚预览；连接内核后可用"})` 并 return；`preview.status==="active"` 的横幅/RollbackBar 分支在 mock 下**不可达**（`engine` 的 `mockMode ? "mock"` 分支已成死代码）。残余：无 mock 拒绝路径测试；按钮仍可点（点击后报错，非"禁用+原因"） |
| **P0-2** | 树忽略 `representation_honesty.degraded` → 降级显示绿"正常" | **关闭（有条件）** | `model.ts::resolveStepStatus` 读 `representation_honesty.degraded / degraded_reason`（兼容旧顶层 `degraded`），优先级 fillet_checks → healing_warning → real degraded → live。契约字段核对：`SNAPSHOT_HONESTY_FIELD = "representation_honesty"`（`contract_v3.rs:354`），`RepresentationHonesty { degraded, degraded_reason }`（`:384-395`），多体聚合显式 degraded（`evaluator.rs:766-800`）。`model.test.ts` 新增"reports the kernel representation_honesty.degraded channel as degraded, never live"。残余：无真实多体聚合响应 e2e；字段缺失时仍归 `live`（契约口径为 "not stateable"，合成/mock 快照可接受，但建议区分 unknown）；`fillet_checks` 死分支保留 |
| **P1-3** | G4 embedded 时间线 testid 与 G1 抽屉重名 | **关闭** | G4 改为 `timeline-steps-track` / `timeline-playback-progress`（`TimelineTrack.tsx:49,60`、`PlaybackControls.tsx:120`），G4 测试同步；G1 保持 `timeline-track` / `timeline-progress`（`layout/TimelineDrawer.tsx:46,57`）；全仓 grep 旧 id 仅剩 G1/AppShell 自身，无歧义。残余：展开态仍同时显示 G1 footer 轨 + G4 轨（双进度显示，P2 UX）；未加"整壳 + WorkbenchRuntime"集成测试 |
| **P1-1** | UTF-8 字节偏移当 JS UTF-16 下标 | **开放** | 未修。新语句边界逻辑进一步依赖该假设：`endByte`/`indexOf(";")`/`start_byte` 混用字节与码元，含中文注释/字符串的源上会错位——可能把下一条语句并入截断结果或漏判 `sharesStatement`（`1a26daf` 部分修复，见 §⑨） |
| **P1-2** | R2 测试只用 stub + 合成 span | **部分** | 新增 3 条边界单测（单语句截断、同管道拒绝、degraded 通道），仍无 live 内核端到端、无 mock 拒绝路径组件测试 |
| **P1-4** | 03 §4.6 P0 失败节点 + 回滚修复入口 | **开放** | 无改动（tree/timeline 仍无失败节点） |
| **P1-5** | live 逐键 evaluate（无 debounce/AbortSignal/序号） | **开放** | 无改动（`useEditorState.ts` 仍每键 `setSourceCode` → live 立即 `syncWithBackend`） |
| **P2-1…P2-5** | 见 §④ | **开放** | 其中 P2-2（REPORT 口径）因整改后文件行数/测试数再变而**更加过期**；P2-4（树/编辑器 Tabs 联动）、P2-5（mock 失败后 backendStatus）未动 |

### ⑧.3 三类真实 span 的语句边界行为（要求 1 的复核）

设 `truncateSourceAtStep(source, steps, i)`，真实后端 span = `PipelineCall.span`（`parser.rs:754-771`，止于右括号；`evaluator.rs:435` 写入快照）：

| 类 | 形态 | 当前行为 | 判定 |
|---|---|---|---|
| A 单算子 let | `let a = box(...);` | 头 `)` 非 `;` → 向后找到本语句 `;` → 截断 `let a = box(...);`（`sharesStatement=false`） | ✅ 可解析。`model.test.ts` "cuts at the enclosing statement…" 覆盖（`SOURCE` 中 `box` 与 `cylinder` 分属两条 let，输出恰为 `"let a = box(dx = 10.0mm);"`） |
| B 多算子管道，目标非该 let 最后一个算子 | `let c = base \|> op1(...) \|> op2(...);`，i=op1 | 找到语句 `;` 后，后续 op2 的 `start_byte ∈ [startByte, statementEnd)` → `null` 拒绝，`useFeatureTree` 报"共享同一条语句（多算子管道），暂不支持逐步预览截断" | ✅ 诚实（截断无法表达"半个管道"，03 §4.3 的"注释掉后续行"对同一管道同样不可行）；测试 "refuses a per-step preview when later steps share the same pipeline statement" 覆盖 |
| C 多条 let，目标是某条 let 的最后一个算子 | `let a=...; let b=...;`，i 在 a 语句末 | 语句边界截断到 a 的 `;`；后续 let 的 step `start_byte > statementEnd` → 不判共享 → 返回 a 前缀 | ✅ 可解析（与 A 同代码路径；A 的测试即含"后续独立语句"场景） |

**能力边界（必须写进 UI/REPORT）**：R2 现在只能做到**语句粒度**——`let` 内多算子管道的中间步一律拒绝。对"一条 `let` 一个管道"的 demo 源（`valve_housing = box |> drill_hole |> pattern_circular |> fillet`），**中间 3 步点击后都会报错横幅，最后一步 fillet 因"已在最后一步"本就禁用 → 整份 demo 没有任何可预览目标**。这不是 bug（截断语义无法表达半管道），但产品文案仍叫"回滚到此处（预览）"且按钮可按，用户会以为坏掉。建议：在 `previewDisabledReason` 里**预先**判定并禁用+可见原因（"该步在管道中间，仅能按语句粒度回滚"），而不是点击后报 `role=alert`；此点作为 P1-4 的同族 UX 待办。

### ⑧.4 残余风险与待办（建议顺序）

1. **P1-1（编码转换）**：`truncateSourceAtStep` 入口先把 UTF-8 字节偏移换为 JS 下标（`TextEncoder` 建映射），或对非 ASCII 源禁用 byte 路径并回退到行路径 + 明确提示。补一条含中文注释的模型测试。
2. **语句边界的两处文本假设**：①`indexOf(";")` 不跳过注释/字符串——若 call span 与真实 `;` 之间出现含 `;` 的 `/.../` 行尾注释会截错（建议用真 lexer 或至少跳过 `//` 后的剩余行）；②`>2000` 或找不到 `;` 时返回 null，而 `useFeatureTree` 对**所有** null 统一报"共享同一语句"，对①②两种原因文案不准确（建议 `truncateSourceAtStep` 返回带原因的结果对象）。
3. **能力边界 UX**：如 ⑧.3 所述，R2 从"逐步回滚"降级为"语句粒度回滚"，`labels.ts`/REPORT/验收表需同步；否则 G-5"特征树回滚逐项可点且行为与说明一致"仍不成立。
4. **P0-2 集成验证**：建议用真实 `/api/evaluate` 多体聚合响应（两个 root body）跑一次树渲染，确认 `__workspace_aggregate__` 行显示"降级"而非"正常"；OCCT 降级圆角场景各一条。
5. **P1-4 / P1-5 / P2-2**（失败节点、live 逐键 evaluate、REPORT 数字与集成配方）维持 §④ 清单，未见整改。
6. **包装链路已可签**：dist/清单/exe 重建与 `wp_i5_offline_ui` 8/8 本机复现，G7 可据此继续。

### ⑧.5 复审判定

- **P0-1（live + mock）、P0-2、P1-3：关闭**（P0-1 live 的关闭含一个条件：只承诺语句粒度；`P1-1` 修好之前，含非 ASCII 源码上的截断仍不可信）。
- **G4 可解除 P0 阻断**，进入 G7 集成；但"R2 语义回滚"当前应表述为"**按语句粒度的真实重算**，管道中间步不支持"，不得按"逐步回滚"宣传。
- **剩余阻断（升级为"可信"前）**：P1-1（编码）、P1-4（失败节点/或 Lead 豁免）、P1-5（live 逐键）、P2-2（REPORT 口径）。C2/C3/C5 关闭；**C1 基本关闭（live 复验未做）、C4/C6 仍开放**（C4=编码，C6=失败节点+报告）。
- 本报告总判定从"有条件通过"更新为：**有条件通过（P0 已清；剩 P1 三项 + REPORT 口径）**。

---

## ⑨ 二次复审记录（提交 `1a26daf` · 2026-12-09 01:55–02:05，仅前端只读验证）

- 复审对象：`1a26daf`（父 `f9bef22`）。G4 相关改动仅 `features/tree/model.ts`（+36）与 `model.test.ts`（+34）；P1-4/P1-5/P2 相关文件均未触碰。按 Lead 要求**未跑** `vite build`/`cargo`（三构建门禁在后台），本轮只做 `tsc` + `vitest`。
- 本节只追加，不改 §①–§⑧ 的原判定。

### ⑨.1 实测（本机，只读；不含 build/cargo）

```bash
cd /g/newcad
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit      # → 0 行，exit 0
node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/tree
# → 2 files / 39 tests passed（model 22 + panel 17）
node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/tree src/features/editor src/features/timeline
# → 7 files / 95 tests passed
node "$PNPM" --dir apps/workbench-ui exec vitest run        # → 64 files / 534 tests passed
```

| 项 | 实测 | Lead 声称 | 结论 |
|---|---|---|---|
| `tsc` | 0 错 | 0 错 | ✅ |
| `src/features/tree` | **39 条**（model 22 + panel 17） | 41 条 | ❌ Lead 多算 2 条（P3 记账） |
| 全仓 vitest | **64 文件 / 534 条全绿** | 534 | ✅ |
| vite build / cargo | 按指示**未跑** | 三构建门禁后台跑 | 本轮不判（以 Lead 门禁日志为准） |

### ⑨.2 P1-1 判定：**部分关闭（不能判全关）——点名一个 UTF-8 × 语句边界组合漏洞**

**已修好的部分（✅）**
- 新增 `byteOffsetToCharIndex()`（`model.ts:410-424`）：`TextEncoder` 取 UTF-8 字节、`TextDecoder` 解前缀得到 JS 字符下标；越界返回 `source.length`，异常回退旧行为。
- `byteAccurate` 改用 `TextEncoder().encode(source).length`（`model.ts:434-445`），不再用 `source.length` 比较 UTF-8 字节偏移。
- 截断点全部改用字符下标：`head = source.slice(0, endIndex)`、`source.indexOf(";", endIndex)`（`model.ts:455-463`）。
- 新增 2 条测试（映射正确性 / 非 ASCII 文档语句边界截断），本机通过。

**仍存在的组合漏洞（❌ P1-1b，点名）**：`sharesStatement` 判定仍混用单位（`model.ts:465-471`）——

```ts
const sharesStatement = steps.some((candidate, index) =>
  index > stepIndex &&
  candidate.source_span.start_byte >= startByte &&
  candidate.source_span.start_byte < statementEnd);   // ← UTF-8 字节 vs JS 字符下标
```

`candidate.source_span.start_byte` 是 **UTF-8 字节**，`statementEnd` 是 **JS 字符下标**。当目标语句之前的非 ASCII 文本（中文头注释 / 中文参数）产生的"字节−字符差"大于"后续同语句 step 起点到语句末的字符距离"时，后续 step 被漏判为"不同语句"→ `sharesStatement=false` → 返回**整条语句**而不是 `null` → **R2 预览静默多展示后续步，而横幅仍称"已按第 i 步截断源码重算"**（P0-1 原有 over-show 类在非 ASCII 文档复发）。

**可复现数值（按 `1a26daf` 源码逐行复刻该算法跑出，未调模块本身）**：
- 源 = `// 说明：这是一个带孔盖板的模型注释，中文前缀足够长以放大 UTF-8 字节与 JS 字符之差。\n` + `let part = box(dx = 10.0mm) |> fillet(radius = 1.0mm) |> shell(thickness = 1.0mm);`
- chars=133 / bytes=203 / excess=70；target=step0（管道中间步，本应拒绝）：
  - `endIndex=77`、`statementEnd=132`；step1 `start_byte=151` → `151 < 132` 为 false → `sharesStatement=false`
  - 返回的 `source` **包含 `|> fillet(...) |> shell(...)`**（后续 2 步被一并求值）
- 对照组（ASCII 注释、短中文注释）均正确返回 `null`——说明不是完全失效，只漏判"长非 ASCII 前缀/长中文参数"场景。
- 触发条件：`byteExcess(源在 candidate 起点之前) > charDistance(candidate 起点 → 语句末)`；中文注释约 25–30 字 + 多算子管道即命中，目标步越靠管道前段越易命中，属现实场景。

**修复建议**：把 `candidate.source_span.start_byte` 也过 `byteOffsetToCharIndex()` 再与 `statementEnd` 比较（或统一到字节域：`TextEncoder().encode(source.slice(0, statementEnd)).length`）；补一条"长中文前缀 + 多算子管道中间步必须 `null`"的测试。**修好前 P1-1 只能判"映射已修、组合判定未修"，不能判关闭。**

（可选 P3）`byteOffsetToCharIndex` 用非 fatal `TextDecoder`：若 `byteOffset` 落在多字节字符中间会解出 U+FFFD、下标**前向偏一位**；真实内核 span 止于 ASCII token，不会命中，但伪造 span/非内核 provider 可触发，建议按 UTF-8 边界对齐或标记不可用。

### ⑨.3 其余 P1 / P2 状态（本轮复核）

| 项 | 状态 | 证据 |
|---|---|---|
| P1-2 R2 测试可信度 | **部分** | 新增 2 条 UTF-8 单测，但仍是合成 span、无 live 内核 e2e；且未覆盖 ⑨.2 的"同语句共享 + 长非 ASCII 前缀"场景（正是当前漏洞） |
| P1-3 testid | **关闭（维持 §⑧）** | 未回退 |
| P1-4 失败节点（03 §4.6 P0） | **仍开放** | 本 commit 未触碰 tree/timeline；仍无"⑥ ? 未建成"节点 / 回滚修复入口 |
| P1-5 live 逐键 evaluate | **仍开放** | `features/editor/useEditorState.ts:262` 仍每键 `setSourceCode` → live 立即 `syncWithBackend`；本 commit 未改编辑器 |
| P2-1 发明算子 `sweep_profile` | 开放 | `features/editor/syntax.ts:106` 未动 |
| P2-2 REPORT 口径 | 开放（更过期） | `docs/evidence/gui_waves/WP-G4/REPORT.md` 自 `fb806e1` 后未更新；仍 37 文件 / 4,222 行 / 90 条 / 62·515，§11.2 配方仍不可编译 |
| P2-3 §4.4 分组带 / §4.5 gutter ④⑤ / 45% 弱化 | 开放 | 未动 |
| P2-4 树↔编辑器 Tabs 联动不可同时观察 | 开放 | 未动 |
| P2-5 mock 预览失败后 backendStatus 不恢复 | 开放 | 未动 |

### ⑨.4 判定更新（不改写 §①–§⑧）

- **P1-1：部分关闭**——行号映射与字节门槛已修；`sharesStatement` 单位混用未修，**P1-1b 是当前唯一已知会产生错误预览结果（静默 over-show）的缺陷**。
- **P1-4、P1-5 仍开放**；**P2 全部开放**（P2-2 因 REPORT 未更新而加重）。
- 整体仍 **有条件通过**；可判"可信"的前置：① 修 P1-1b + 测试；② P1-4 实现或 Lead 显式豁免；③ P1-5 给出 debounce/AbortSignal/序号方案或明确记为已知限制；④ 更新 WP-G4 REPORT 的数字与集成配方。
- 记账 P3：`1a26daf` 提交信息称 "src/features/tree 41 条"，实测 **39 条**；本轮未复跑打包链（按指示），`1a26daf` 的 dist/清单/exe 一致性以 Lead 三构建门禁为准。

---

## ⑩ 三次复审记录（提交 `4cb334e` · 2026-12-09 02:05–02:10，仅前端只读）

- 复审对象：`4cb334e`（父 `1a26daf`）。G4 侧改动仅 `features/tree/model.ts`（+16）与 `model.test.ts`（+30）；同 commit 另含 G6/integration/文档改动（不在本报告范围）。按 Lead 要求**未跑** `vite build`/`cargo`（三构建门禁在后台），只做 `tsc` + vitest。
- 本节只追加，不改 §①–§⑨ 的原判定。

### ⑩.1 实测（本机，只读）

```bash
cd /g/newcad
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit            # → 0 行，exit 0
node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/tree
# → 2 files / 40 tests passed（model 23 + panel 17）
node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/tree src/features/editor src/features/timeline
# → 7 files / 96 tests passed
node "$PNPM" --dir apps/workbench-ui exec vitest run              # → 64 files / 537 tests passed
```

| 项 | 实测 | Lead 声称 | 结论 |
|---|---|---|---|
| `tsc` | 0 错 | 0 错 | ✅ |
| `src/features/tree` | **40 条**（model 23 + panel 17） | （未单称；全仓 537） | ✅ 与全仓一致 |
| G4 域 | 7 文件 / **96 条** | — | ✅ |
| 全仓 vitest | **64 文件 / 537 条全绿** | 537 | ✅ |
| vite build / cargo | 按指示**未跑** | 三构建门禁后台跑 | 本轮不判 |

### ⑩.2 P1-1b 判定：**关闭**

**代码核对（`model.ts:465-475`）**：`sharesStatement` 现为
```ts
const startIndex = byteOffsetToCharIndex(source, startByte);
const sharesStatement = steps.some((candidate, index) => {
  if (index <= stepIndex) return false;
  const candidateStart = byteOffsetToCharIndex(source, candidate.source_span.start_byte);
  return candidateStart >= startIndex && candidateStart < statementEnd;
});
```
候选步起点与目标步起点都先转为 **JS 字符下标**，再与同样是字符下标的 `statementEnd` 比较——**字节/字符单位不再混用**；上界/下界语义（同语句后续步起点 ∈ [目标起点, 语句末)）正确。

**矩阵复核（按 `4cb334e` 源码逐行复刻算法跑出，未调模块；6 例）**：

| 例 | 场景 | 期望 | 实测 |
|---|---|---|---|
| a | 长中文前缀（excess 70）+ `box |> fillet |> shell`，target=step0（管道中间步，§⑨ 原失败例） | `null` | ✅ `shares`（不再 over-show） |
| b | 长中文前缀 + `let a=box(...); let b=a |> fillet(...);`，target=step0（不同语句） | 截断到 `let a = box(...);` | ✅ 精确截断 |
| c | 长中文前缀 + 管道末算子 + 后续独立 let，target=管道末算子 | 截断到该语句 `;` | ✅ |
| d | ASCII 对照：管道中间步 | `null` | ✅（与修复前行为一致，无回归） |
| e | 非 ASCII 字符串参数写在目标语句内 + 管道中间步（§⑨ 未点名的另一 over-show 形态） | `null` | ✅ `shares`（新逻辑顺带修好） |
| f | 长中文前缀 + 三条独立 `let`，target=第一条（无共享） | 正常截断（不得过度拒绝） | ✅ 精确截断 |

**回归测试**：新增 "UTF-8 + shared statement interaction (G4 review P1-1b)"——≥25 字中文前缀 + `base |> drill_hole |> fillet` 中间步断言 `truncateSourceAtStep(...) === null`；tree 40 条全绿，覆盖了原漏洞形状。

**"是否引入新的边界回归"判断：未发现功能性回归。** ASCII 行为等价（字节=字符，原有 P0-1 边界测试全绿）、不同语句不误拒（例 b/f）、管道末算子仍可截断（例 c）、无需截断的路径未变。剩余为稳健性 P3（不影响当前产品路径）：
1. 合成 span（`start_byte=0`）的候选步 + 目标 `startIndex=0` 时可能误判"共享"→ 误拒。真实内核只有多体聚合 span=0 且恒为末步（预览本就禁用），mock 预览已拒绝 → UI 不可达；建议加 `candidate.source_span.start_byte > 0` 或 `candidateStart > startIndex` 严格比较防御。
2. 每次 `truncateSourceAtStep` 对每个候选步都重新 `TextEncoder().encode(source)`（O(N·源长)），当前规模无感；可一次编码/建映射。
3. 既有风险（**非本次引入**）：源码编辑后 `steps` 尚未随异步 `syncWithBackend` 刷新时点预览，span 与当前 `source` 可能不一致（`byteAccurate` 仍可能通过）。建议预览入口在 `pendingBackendSync` 或 source 签名不匹配时禁用并给出原因。

### ⑩.3 其余 P1 / P2 现状（本轮）

| 项 | 状态 | 证据 |
|---|---|---|
| P1-1（含 P1-1b） | **关闭** | ⑩.2；§⑨ 的映射/字节门槛修复保留 |
| P1-2 R2 测试可信度 | **部分（维持）** | 新增 1 条 P1-1b 回归；仍无 live 内核 e2e、无 mock 拒绝路径组件测试 |
| P1-3 testid | **关闭（维持 §⑧）** | 未回退 |
| P1-4 失败节点（03 §4.6 P0） | **仍开放** | 本 commit 未触碰 tree/timeline；仍无"⑥ ? 未建成"节点 / 回滚修复入口 |
| P1-5 live 逐键 evaluate | **仍开放** | `features/editor/useEditorState.ts:262` 仍每键 `setSourceCode`；本 commit 未改编辑器 |
| P2-1 发明算子 `sweep_profile` | 开放 | `features/editor/syntax.ts:106` 未动 |
| P2-2 REPORT 口径 | 开放（仍过期） | `docs/evidence/gui_waves/WP-G4/REPORT.md` 最新提交仍为 `fb806e1`；仍 37 文件 / 4,222 行 / 90 条 / 62·515，§11.2 配方不可编译 |
| P2-3 §4.4 分组 / §4.5 gutter ④⑤ / 45% | 开放 | 未动 |
| P2-4 树↔编辑器 Tabs 联动 | 开放 | 未动 |
| P2-5 mock 失败后 backendStatus | 开放 | 未动 |

### ⑩.4 判定更新（不改写 §①–§⑨）

- **P1-1 整体关闭**（映射、字节门槛、共享语句单位一致性均修，矩阵 6 例 + 回归测试复核通过；未发现新功能回归）。
- **仍开放**：P1-2（部分，验证缺口）、P1-4、P1-5；P2 全部。
- 整体维持 **有条件通过**；可判"可信"的前置收敛为：① P1-4 实现或 Lead 显式豁免；② P1-5 给出 debounce/AbortSignal/序号方案或明确记为已知限制；③ 更新 WP-G4 REPORT 数字与集成配方（P2-2）。P1-1b/P1-1、P0-1/P0-2、P1-3 均已关闭。
- 本轮未复跑打包链（按指示）；`4cb334e` 的三构建门禁结果以 Lead 日志为准。

---

### 附：复核命令与证据位置（可逐条复跑）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit                      # exit 0
node "$PNPM" --dir apps/workbench-ui exec vitest run \
  src/features/tree src/features/editor src/features/timeline              # 交付态 90；整改后 93
node "$PNPM" --dir apps/workbench-ui exec vitest run                       # 交付态 63/518；整改后 64/525
```
> `src/features/tree` 单跑：交付态 34 条（17+17）；整改后 37 条（20+17）。
> `cargo test -p aether-app --test wp_i5_offline_ui`（需 `PATH=/c/Users/zsfzr/.cargo/bin:$PATH`）：整改后 8/8。

- G4 自证日志（只作线索，未采用）：`docs/evidence/gui_waves/WP-G4/logs/{tsc,vitest-g4,vitest-full,constraints}.log`
- 后端 span 语义：`crates/aether-lang/src/parser.rs:754-771`、`evaluator.rs:435`、`lexer.rs:42,85-110`
- 真实降级契约：`crates/aether-contracts/src/lib.rs:641-654`、`contract_v3.rs:384-395`
- evaluate 工作区副作用：`crates/aether-app/src/server.rs:48-101`
- 集成挂载点：`apps/workbench-ui/src/integration/WorkbenchRuntime.tsx:72-99`、`src/main.tsx:20`
