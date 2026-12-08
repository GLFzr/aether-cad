# WP-G6 · 交付 / 导入 / 诊断 / 能力面（MCP 客户端）— 独立审查（无记忆复核）

| 项 | 值 |
|---|---|
| 审查对象 | `src/api/{mcpClient,errors,endpoints}.ts`、`src/features/{capabilities,delivery,import,diagnostics}/**`、`src/lib/{featureMessages,fileDownload,clipboard}.ts`、`WP-G6/REPORT.md` |
| 要求来源 | `docs/GUI_OVERHAUL_PLAN.md` §3 D-048/D-052/D-054、§5 G6 行、§7 G-7；`docs/evidence/gui_research/05_kernel_capability_matrix.md` §2.2/§2.3/§2.5/§6.2（H5/H6/H15/H16）/§6.3；G0 `design/contracts.ts`（6 态 `StatusKind`）与 primitives |
| 基线 | `HEAD=cb37530`（本 WP 未 commit，与 REPORT 一致）；工作树含 G0/G1/G2…G5 并行未提交改动 |
| 审查时间 | 2026-12-08 23:44–23:58（Asia/Shanghai） |
| 只读声明 | 本次复核只写本文件；未改代码、未 commit |

---

## ① 判定

**有条件通过（Conditional Pass）。无 P0。**

- 阻断验收的条件（P1）：① `tools/call` 等非幂等请求的自动网络重试未做幂等保护；② STEP 导入后的工作区状态未闭环（`cadStore` 旧源码/旧探测仍会被显示，须 G7 接线）；③ 计划 §5 G6 行明列的「图纸预览（SVG）」未交付。
- 核心诚实性红线逐条核对成立：先探测后启用、501/refused 带内核原因并禁用、回执 schema 实测且绝不回填 AP242、能力清单来自实时 `tools/list`（无本地 fallback）、`library-only`/`absent` 与 05 报告一致、导入「仅摘要」与 STEP 破坏性后果明示、422 refusal 不当成功也不当崩溃。
- 契约形状与内核实测一致（`crates/aether-mcp/src/server.rs:17-92`、`honesty.rs:36-90`、`tools.rs:3919-3956`）；错误归一化与 05 §2.2 路由面一一对应；未改 `backendClient.ts`/`cadStore.ts`；零新依赖、零外链、零硬编码色、dist 零改动。

---

## ② 实测摘要（本次亲自跑）

```bash
# 环境：/g/newcad；Node v24.21.0；pnpm 同 Lead 配方
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
#   → exit 0，0 行输出（23:56 复跑）

node "$PNPM" --dir apps/workbench-ui exec vitest run \
  src/api src/features/capabilities src/features/delivery src/features/import src/features/diagnostics
#   → Test Files 7 passed (7) · Tests 42 passed (42)（23:57）

node "$PNPM" --dir apps/workbench-ui exec vitest run
#   run A（23:45，并行 WP 改树中）：4 files failed / 6 tests failed（计数在一次更早运行中为 6 files/3 tests，两次间隔中树在变）
#   run B（23:56，最终）：Test Files 62 passed (62) · Tests 515 passed (515)，exit 0
```

**全树红/绿分开记录**：run A 的失败文件全部在 **G2 写域**——`src/commands/catalog.test.ts`、`src/commands/dsl.test.ts`、`src/shortcuts/useShortcuts.test.tsx`、`src/features/line-editor/parse.test.ts`（plan §5 G2 行写域），无一处属于 G6 写域；G6 的 7 个测试文件在两次全树运行中均绿。run A→run B 计数变化是并行 WP 提交前改树的正常现象，非 G6 回归。

**与作者时点对照**：REPORT §9 记录的当时全树红（G4 `TimelineDrawer.test.tsx`、G0 `token-contract.test.ts`）已被并行 WP 修好；当前全树全绿，G6 的「全树失败均非本 WP 写域」在两次观测中都成立。

**纪律核对（实测）**：
- `git status --porcelain`：G6 新增 **33** 个文件（26 非测试 + 7 测试）；`backendClient.ts`、`cadStore.ts`、`package.json`、`pnpm-lock`、`dist/**` 均 **0 改动**；`HEAD` 未变，作者未 commit。
- G6 生产代码 `grep` 无 `http(s)://`、无 `#rrggbb`/`rgb()`/`hsl()`（仅测试 fixture 用 `http://kernel.test`）；非相对 import 仅 `react`/`zustand`/`lucide-react`/`vitest`/`@testing-library/react`。
- 与内核只读对账：`aether_export_manufacturing_bundle` 回执字段 `schema/schema_error/schema_source/bundle/bundle_info/unavailable/pmi/drawing`（`tools.rs:3923-3956`）与 `probe.ts`/`exportKind.ts` 读取字段逐一吻合；AP242 开关是真实参数 `use_ap242`（`tools.rs:355,3625-3626`），inputSchema 未声明 `precision`（`tools.rs:347,355`）；29 个工具名与本地面板分类表逐一吻合（comm 核对：分类表 29 名 = 内核 29 工具，无多余/缺失）。

---

## ③ 七维度结论

### 维度 1 · MCP 契约正确性 — **有条件通过**

- **形状**：`initialize`（protocolVersion/capabilities/serverInfo）、`tools/list`（name/description/inputSchema）、`tools/call`（params.name/arguments）与内核 `server.rs:17-92` 完全对应；`honesty.rs:36-90` 的 `supported/status/source/reason/hint/content` 被 `mcpClient.ts:397-508` 正确归一化（`payload` 去掉 `content`，`content` 保留）。
- **HTTP 200 仍可能是 error**：`post()` 永远解析 body（`mcpClient.ts:241-303`），`callTool` 以 body 的 `error` 判 `isError`（`:462-480`），`initialize`/`toolsList` 抛错（`:327-349,381-433`）；未把 200+error 当成功。
- **超时/取消/重试/去重分工**：deadline 优先 `AbortSignal.timeout` + 旧环境 `AbortController` fallback（`errors.ts:494-539`）；超时与 caller abort 都归 `kind:"timeout"` 且不重试（`:548-609`）；仅 fetch 抛出的网络错误重试 1 次；`tools/list`/`tools/call` 默认参数并发去重（`mcpClient.ts:294-302`）；带自定义 `signal`/`timeoutMs` 的调用不参与去重（`:294`）。
- **P1-1（见 ④）**：`errors.ts:541-547` 注释断言「重试只发生在请求未到达内核的网络错误」，该断言不可证（连接已建立后断连同样表现为 network error），而 `tools/call` 也继承默认 `retries=1`（`mcpClient.ts:227,261-267`），`AetherApi` 对 POST/DELETE 同样重试（`endpoints.ts:514-535`）。内核无幂等键，理论上可重复提交副作用。G6 自身只调用只读导出工具，故不阻断本 WP，但该客户端被 REPORT §11.3 推荐给其他 WP，必须修。
- **P2**：`tools/call` 的 result 缺失/非对象时被判为 `supported:true,statusKind:"live"`（`mcpClient.ts:482-507` + `errors.ts:402`）；JSON-RPC error 分支返回 `supported:false`（`mcpClient.ts:469-479`），与「supported:false = 显式拒绝」的类型注释（`mcpClient.ts:117-125`、`errors.ts:377-394`）语义冲突，消费方若先看 `supported` 可能把 dispatch error 误当 refusal。

### 维度 2 · 诚实性红线 — **通过**（边界项见 ④ P2）

- **先探测后启用**：探测双源（MCP bundle 回执 + `POST /api/drawing/summary`）在挂载/几何变化时执行（`DeliveryPanel.tsx:165-223`、`probe.ts:197-296`）；按钮仅在 `mode!=="probing"` 且 `entry.status==="live"` 时可点（`DeliveryPanel.tsx:348-353`）；无 bytes 且无原因 → `unknown` 且禁用（`probe.ts:87-94`），不开绿。
- **501/refused**：501/409/（import 路径 + hint 的）422 统一归 `refused`（`errors.ts:262-307`）；导出实测拒绝当场 `markKind()` 禁用并显示内核原因+hint（`DeliveryPanel.tsx:287-316`；测试 `DeliveryPanel.test.tsx:211-271` 用真实 501 证明→refused+禁用）。导入 422 显示 refused 面板并明写「工作区未被修改」，无 hint 的 422 走可复制 ErrorState（`ImportWizard.tsx:184-190,312-361`；`errors.test.ts:59-78`、`ImportWizard.test.tsx:110-156`）。
- **回执 schema 实测、不回填 AP242**：MCP 路径读取内核从 `FILE_SCHEMA` 实测的 `schema`/`schema_error`（`exportKind.ts:143-171`）；`schema` 缺失→`null`+`schemaError`，显示「schema 无法实测」（`DeliveryPanel.tsx:626-632`），请求 AP242 但实测非 AP242 家族→`degraded` + 显式 mismatch（`exportKind.ts:146-149`、`DeliveryPanel.tsx:583-599`、测试 `DeliveryPanel.test.tsx:194-209`）；HTTP STEP 路径客户端自行从返回字节解析 `FILE_SCHEMA`，无声明则 `schema:null+schemaError`（`endpoints.ts:426-438,686-694`）。
- **能力清单来自实时 `tools/list`**：`CapabilitiesPanel.tsx:98-136` 只渲染 `toolsList()` 返回值；失败→ErrorState+重试，无本地 fallback（测试 `CapabilitiesPanel.test.tsx:164-181`）；`grouping.ts:42-98` 仅是**分类表**（未知工具按关键词归类，绝不丢弃/伪造），不是清单。
- **library-only / absent 与 05 一致**：`grouping.ts:209-259` 7 条与 05 §4.2（面/边测量 absent）、§4.3（钣金 library-only）、§4.4（3DXML/Parasolid/JT/OBJ absent）、§4.5（装配/BOM/干涉/DOF library-only）、§4.6（FEA、63 行标准件 library-only）、§2.5（resources/read·prompts/get absent）逐条对应；状态词直接取自 `contracts.STATUS_LABEL_KEYS`（`CapabilitiesPanel.tsx:339-343,419`），未自建映射、未冒充 refused/unknown（测试 `CapabilitiesPanel.test.tsx:139-162`）。
- **边界项（不扣维度，记 P2）**：交付面板头部在探测完成即显示 `live` 徽标「导出中心」，即使全部通道 refused（`DeliveryPanel.tsx:371-376`）；交付拒绝行未复述「模型未修改」保证（G0 StatusPill 约定，`DeliveryPanel.tsx:503-508`）；AP242 关闭在默认 OCCT 构建会让整个 bundle `supported:false`（内核 `tools.rs:3645-3654`）→ 面板全禁用并显示原因（诚实），但 REPORT §4 未记录该行为。

### 维度 3 · 导入向导 — **有条件通过**

- **三格式端点**：`.stp/.step→/api/import/stp`、`.dxf→/api/import/dxf`、`.igs/.iges→/api/import/igs`（`detect.ts:21-46`、`endpoints.ts:722-752`）；DXF 带容差时改走 JSON body（`dxf_base64`+`endpoint_tolerance_mm/chord_tolerance_mm/layers`），与内核 `server.rs:602-700` 的 JSON 分支一致，避免原始 body 形态静默忽略参数（`endpoints.test.ts:168-193`）。
- **`degraded_reason` 原样**：`summarize.ts:107,149,193` 取原文，`ImportWizard.tsx:381-393` 单独橙色块展示；测试用 Z 投影/AP203 原文断言（`ImportWizard.test.tsx:84-108,158-203`）。
- **「仅摘要」声明**：`messages.ts:30-37`（含「本面板不生成可编辑几何」「STEP 有真实 B-Rep 句柄但无特征树」「DXF/IGES 仅草图 profile」），作为 notes 常驻成功视图（`summarize.ts:142/186/231`、`ImportWizard.tsx:428-432`）。
- **422 refusal**：不当成功（refused 视图、无成功结果）也不崩（可复制原因+hint）；`errors.ts:283-285` 只在 import 路径且带 hint 时归 refused，解析失败的 422 归 http 错误并走 ErrorState——与内核「`supported:false` 分支带 hint / `Err` 分支不带」的实现吻合（`server.rs:493-503,681-691`）。
- **STEP 破坏性后果已对用户明示**：`import.result.workspace.activated`＝「构造快照与源码被清空」+ `honestyStep`（`messages.ts:31-37`），`ImportWizard.tsx:395-399`。
- **P1-2（集成阻断）**：导入成功后组件只调用可选的 `onImported`（`ImportWizard.tsx:59-64,180`），当前树无任何调用方；`cadStore`（冻结，本 WP 不得改）不会清旧源码/旧参数、也不会 bump `geometryRevision`，而交付面板探测签名依赖 `geometryRevision`（`DeliveryPanel.tsx:163-180`）→ 集成后编辑器/时间线/参数/交付面板都会继续显示导入前的失效状态。REPORT §10.4/§11.3 已如实披露并给出接线配方，但必须由 G7 落地，否则构成「谎」。
- **P2**：本地格式错误（不支持的扩展名/读文件失败）后 `lastBytes.current` 未被清空，ErrorState 的「重试」会重跑**上一个成功文件**（`ImportWizard.tsx:196-213` + `:344`）。

### 维度 4 · 诊断中心 — **通过**

- **聚合来源**：`cadStore.lastError`（合成 `store` 条目，`DiagnosticsPanel.tsx:113-132`）+ API/MCP 归一化错误自动上报（`errors.ts:660-685` 观察者；`diagnosticsStore.ts:156-158` 模块加载即订阅）+ 导出/导入的 refusal/回执（`DeliveryPanel.tsx:268-307`、`ImportWizard.tsx:155-171`）。无伪造条目。
- **六态图例**：`STATUS_KINDS × STATUS_LABEL_KEYS`（`DiagnosticsPanel.tsx:231-243`；测试断言 6 个 pill 与「仅库级/未实现」文案，`DiagnosticsPanel.test.tsx:58-69`）。
- **refused=warning 而非 error**：`errors.ts:172-184` 的 severity 映射 + `DiagnosticsPanel.tsx:73-88` 的 toast 映射；测试用真实 refused 断言 warning（`DiagnosticsPanel.test.tsx:71-110`）。
- **复制/重试**：复制在详情内（`DiagnosticsPanel.tsx:155-183,326-346`），重试仅对携带 retry 动作的条目出现（`:336-346`）；回执 payload 截断 4000 字符 + 「已截断」注记（`:58,257-260`）。payload 只含真实错误体/回执（本机路径可见，无凭据），未发现伪造字段。
- 说明：`DiagnosticSource` 的 `capabilities` 分支目前无写入方（死枚举值，见 P2-9）；自动捕获依赖 `features/diagnostics` 模块被加载（见 ⑤ 集成注意）。

### 维度 5 · API 层质量 — **通过**

- **6 kind 归一化**：`http/jsonrpc/transport/timeout/refused/degraded`（`errors.ts:40-46` 类型表）；400/404/409/422/431/501/502 的映射表（`errors.ts:262-307`）、JSON-RPC（`:347-371`）、网络/超时（`:548-609`）、`supported:false`（`:397-436`）均有实现与关键测试（`errors.test.ts` 7 条覆盖 501/409/502/422 两分支/JSON-RPC/supported:false/degraded/abort）。
- **typed endpoints 对 05 §2.2**：health、evaluate、anchors GET/POST/DELETE、snapshot binary、export（10 kind）、scan、drawing/summary、import stp/dxf/igs、mcp = **13 条 API 全部**有 typed 函数（`endpoints.ts:568-796`）；`ImportDxfOptions`/`DrawingRequestOptions` 字段与内核 `server.rs:883-916,602-700` 对得上（含 `include_iso`）。
- **未误改冻结文件**：`git status` 证明 `backendClient.ts`、`cadStore.ts` 0 改动；只 `import type FetchLike` 与复用 `decodeMeshPacket`（`endpoints.ts:34-36`）。
- **P2**：`AetherErrorKind` 的 `"degraded"` 无任何构造点（grep：api/ 下 0 处 `kind:"degraded"`），REPORT §2.3 表中「MCP degraded→kind degraded」与实现不符（降级由 `McpResult.statusKind`/`ImportSummary.status` 承载）；`exportKind` 对响应体读取失败静默返回空串（见 P2-2）；注释「14 条 HTTP 路由」与 05 §2.2（13 API + OPTIONS/静态 UI）不符（`endpoints.ts:4`）。

### 维度 6 · 纪律 — **有条件通过**

- **零新依赖**：`package.json`/lockfile 0 改动；G6 仅用已装 `react/zustand/lucide-react`；无新 npm 包。
- **零外链 / 硬编码色**：G6 生产代码 grep 无 `http(s)://`、无十六进制/rgb 颜色；颜色全部走 G0 语义 token（`status-*` 在 `tailwind.config.js:66-79`，实际类使用 `text-status-orange` 等）。
- **dist 零改动**：`git status --porcelain -- apps/workbench-ui/dist` 为空；本 WP 未跑构建、未改清单（与 REPORT 一致）。
- **未 commit / 未越权改冻结文件**：`HEAD=cb37530`；`design/contracts.ts` 的 6 态扩展与 `StatusPill` 改动属 Lead/G0（REPORT:38 已注明），G6 只是消费者。
- **P2-7 白名单**：plan §5 G6 写域只列 `src/api/**`、`src/features/{delivery,diagnostics,capabilities}/**`、`src/lib/format.ts`；本 WP 实增 `src/features/import/**`（scope 文字含「导入向导」，但写域路径漏列）与 `src/lib/{featureMessages,fileDownload,clipboard}.ts`（不在写域）。与其它 WP 写域零重叠（逐行核对 plan §5），但无 Lead 书面扩权，REPORT:9 只是自报。

### 维度 7 · 报告准确性 — **有条件通过**

- **准确**：42/42 测试可复现（7 文件：7/10/7/5/5/4/4=42，与 REPORT §8 一致）；§1 文件职责/行数除 `ImportWizard.tsx`（报 446，实测 450）外全部吻合；§10 未覆盖清单逐条与代码实际一致（能力面板不调工具、仅导出/导入被实际调用、无 SVG 预览、会话内存不持久化、resources/prompts 缺口、i18n 本地化、六态同步）；§9 的失败位置是作者时点的真实快照（现已由并行 WP 修复）。
- **偏差**：新增文件「32」实为 33（26 非测试 + 7 测试）；非测试源码「≈4,500 行」实测 **6,519 行**（plan 估算 ≈1.6k 亦偏低）；「14 条 HTTP 路由全部 typed」实为 13 条 API（`endpoints.ts:4` 同误）；§11.2 的注册示例写成 `render: () => <DeliveryPanel />`，而 G1 冻结的 `registerPanel(slot, { component })` 用的是 `component`（`layout/panelApi.ts:47-57,126,150`），照抄会失败；§9 推荐的「重试仅网络错误」安全断言未给幂等性论证（见 P1-1）。

---

## ④ P0 / P1 / P2

### P0（无）

无阻断性缺陷：无硬约束违反（零依赖/零外链/dist/冻结文件）、无新增假按钮、无正常流程下的不诚实状态。

### P1（验收前必须处理）

1. **P1-1 · 自动重试未区分幂等性**（`errors.ts:541-547,548-609`；`mcpClient.ts:227,249-267`；`endpoints.ts:514-535`）
   网络错误对 **所有** method 自动重试一次，包括 `tools/call`（可变更 workspace 的工具：`aether_apply_code_patch`、`aether_import_*`、`aether_git_commit_3d_snapshot`…）、`POST /api/import/*`、`POST/DELETE /api/anchors`。内核无幂等键，「fetch 抛网络错误」不等于「请求未到达内核」（连接已建立后断连同样如此），断连重放可造成重复副作用。G6 当前调用面只有只读导出，故不阻断本 WP；但 `mcpClient` 被 §11.3 推荐给其他 WP，必须：给 `tools/call`/变更型 HTTP 请求默认 `retries:0`（或提供 per-call `retryPolicy:"network-idempotent-only"` 并在类型上强制声明幂等），并修正 `errors.ts` 注释。
2. **P1-2 · STEP 导入后工作区状态未闭环（G7 阻断条件）**
   `ImportWizard.tsx:59-64,180` 只暴露 `onImported`，当前无调用方；STEP 导入会清空内核源码/快照并激活新句柄（内核行为，`messages.ts:36` 已告知用户），但 `cadStore` 仍保留旧 `sourceCode/steps/parameters`，且 `geometryRevision` 不变 → 交付探测不会重跑（`DeliveryPanel.tsx:163-180`）。REPORT §10.4/§11.3 已披露并给出配方（清 store + `connectBackend` + `geometryRevision+1`），G7 必须按配方落地并在验收中演示，否则属「谎」。
3. **P1-3 · 计划内「图纸预览（SVG）」未交付**
   plan §5 G6 行（`docs/GUI_OVERHAUL_PLAN.md:130`）明列「图纸预览（SVG）」；REPORT:307 自述未做，无对应组件/路径。05 §6.3 还要求图纸「残差表 + 未匹配列表」可见——当前只下载原始 summary JSON。请补最小可用预览/残差视图，或由 Lead 书面降 scope 并更新 plan/G-7 对照表。

### P2（可合并后跟进）

1. **探测中取消会卡死 probing**：`DeliveryPanel.tsx:165-210` 的 cleanup 置 `cancelled` 后不再 `resolveProbe`，而 `deliveryCapabilityStore.ts:131-137` 把 `mode:"probing"` 也视为可复用；探测进行中修改零件名（`DeliveryPanel.tsx:219` 依赖）或切换语言都会清掉在途结果并永久停在骨架屏，只能点刷新恢复。建议取消时回写 idle/允许复用改为仅 `mode==="ready"`。
2. **零字节「成功」回执**：`endpoints.ts:678` 用 `safeResponseText`（`errors.ts:612-618`）吞掉 body 读取异常并返回 `""`；图纸导出在响应体读取失败（超时后 abort/断连）时会得到 `bytes:0,content:""` 并作为成功回执显示「导出完成 0 B」。应抛 transport/timeout 归一化错误（或至少标 unknown），并在空内容时拒绝造回执。
3. **缺 result 被判 live**：`mcpClient.ts:482-507` + `errors.ts:402`——`tools/call` 收到 `{}`/无 result 的 200 响应时归为 `supported:true,statusKind:"live"`、`payload:null`。应视为 JSON-RPC 形状错误。
4. **JSON-RPC error 返回 `supported:false`**：`mcpClient.ts:469-479` 与「supported:false=显式拒绝」的契约冲突，消费方易误判；建议 error 分支 `supported` 保持语义中立（如 `undefined`/`true`）或在类型上分离。
5. **`AetherErrorKind:"degraded"` 死变体**：`errors.ts:40-46` 定义但无构造点；REPORT §2.3 表与实现不符。删除或补构造。
6. **报告/注释计数**：33 vs 32 文件、6,519 vs ≈4,500 行、450 vs 446 行、13 vs 14 路由（`endpoints.ts:4`、REPORT:11,19,63）；§11.2 注册示例与 G1 冻结 API 不符（`layout/panelApi.ts:47-57,150`）。
7. **写域扩权**：`src/features/import/**`、`src/lib/{featureMessages,fileDownload,clipboard}.ts` 超出 plan §5 G6 写域（`GUI_OVERHAUL_PLAN.md:130`），无 Lead 书面追认；建议在 REPORT 附 Lead 批准或在合并时转记到 G7。
8. **未覆盖分支**：probe 的「两源冲突→unknown」（`probe.ts:275-287`）与「无字节无原因→unknown」（`probe.ts:87-94`）无直接测试；错误归一化缺 400/429 测试；AP242=false（默认构建整体拒绝）路径无测试、REPORT §4 未记载。
9. **死导出/死枚举**：`MCP_PROTOCOL_FALLBACK`（`mcpClient.ts:54`）、`asExportError`（`exportKind.ts:225-228`）、`importRoutePath`（`detect.ts:37-47`）、`refusalEntry`/`deliveryErrorStatus`（`DeliveryPanel.tsx:695-707`）仅声明/重导出无使用；`DiagnosticSource:"capabilities"` 无写入方。
10. **本地错误后的重试目标错误**：不支持的扩展名/读文件失败后 `lastBytes.current` 未清，ErrorState 的「重试」重跑上一个成功文件（`ImportWizard.tsx:196-213,344`）。
11. **`drawing_svg` 回执 channel 显示 `drawing_dxf`**（`endpoints.ts:116-121`、`delivery/types.ts:65-70`）：该路由是 `/api/export/drawing_svg`，通道列会误导。
12. **面板头部 live 徽标语义**：探测完成即 `status="live"` 文本「导出中心」，即使全通道 refused（`DeliveryPanel.tsx:371-376`）；建议 blocker 存在时用 unknown 或文案改「探测完成」。交付拒绝行未携带 G0 约定的「模型未修改」保证（`DeliveryPanel.tsx:503-508`）。

---

## ⑤ 集成注意（给 Lead / G7）

1. **组件均未挂载**：`App.tsx`/`layout/**` 目前不引用四个面板（grep 仅 feature 自身与测试）。注册必须用 G1 冻结 API：`registerPanel("right"|"bottom", { id, titleKey?, component: DeliveryPanel, order, ... })`（`layout/panelApi.ts:47-57,150`），**不是** REPORT §11.2 的 `render: () => <...>`。
2. **Provider 与 i18n**：必须在 G0 `ToastProvider` 内；feature-local 词条（`features/*/messages.ts`）需按 REPORT §11.3 并入 `i18n/{zh-CN,en}.ts`（键已前缀隔离）。
3. **诊断自动捕获的安装时机**：`diagnosticsStore.ts:156-158` 在模块加载时订阅；若 `features/diagnostics` 只在用户打开诊断面板时才按需加载，则之前的 API/MCP 失败不会进中心。建议壳层启动即 import（或把订阅挂到 API 模块惰性初始化）。
4. **导入刷新（与 P1-2 同一件事）**：`onImported` 必须接（清旧源码/快照/参数、`connectBackend()`、`geometryRevision+1`），否则导入成功后旧内容仍在界面上、交付面板不重探。
5. **第二条导出路径**：G2 的命令 `commands/catalog.ts:1183-1226` 仍走 `cadStore.exportManufacturingFileAsync`→`backendClient`（仅 stp/stl，无回执/无探测）；建议 G7 统一到 `executeDeliveryExport`，避免同一动作两种回执口径（App.tsx 旧导出按钮已由 G1 移除，sheetmetal `.dxf` 假入口不存在）。
6. **探测成本**：挂载/几何变化会真实执行完整 bundle 导出（生成 STEP/STL/3MF+PMI），大件可能逼近 MCP 30s 默认超时；若实测不可接受，只能标记为已知限制（D-048 本轮不改后端，无可用的轻量 capability 路由）。
7. **渠道语义**：交付面板 `drawing_svg` 的 channel 字段显示为 `drawing_dxf`（P2-11），合并前建议在 `endpoints.ts`/`delivery/types.ts` 统一为 `drawing_svg`，避免回执/诊断引用不一致。
8. **六态**：所有面板状态词已统一取 `STATUS_LABEL_KEYS`，Lead 合并 i18n 时勿再造 per-panel 映射；`library-only/absent` 只应出现在能力边界面板（当前如此）。

---

## ⑥ 结论

WP-G6 的**诚实性工程**是本轮做得最扎实的部分：探测双源、拒绝即禁用并保留内核原文、回执 schema 实测且拒绝回填、能力清单实时化、`library-only/absent` 与 05 报告对齐、导入破坏性后果明示——逐条经代码与 42 条单测验证，非「文档话术」。契约形状、错误归一化、路由面与纪律（零依赖/零外链/dist/冻结文件）也通过核对；全树当前 62 文件/515 测试全绿、`tsc` 0 错。

**判定：有条件通过。** 放行条件为 P1-1（重试幂等策略）修复/明确限定，以及 P1-2、P1-3 在 G7 收口（STEP 导入刷新闭环、图纸预览补交付或书面降 scope）。P2 项（尤其探测卡死、零字节回执、注册示例与白名单追认）建议在合并 PR 前一并处理或登记为后续任务；均不改变本 WP 核心交付的可信度。

---

## ⑧ 整改复审（commit `1a26daf`，2026-12-09 01:55）— 原判定不变

> 只读复核（按要求未跑 `vite build`/`cargo`；`1a26daf` 的 dist/清单/exe 重建与 `wp_i5_offline_ui` 8/8 属作者侧证据，本附录不独立复验二进制）。
> 实测：`tsc --noEmit` **exit 0**（0 行）；定向 `vitest run src/api src/features/{capabilities,delivery,import,diagnostics} src/integration` = **8 文件 / 52 用例绿**；全仓 `vitest run` = **64 文件 / 534 用例绿，exit 0**。

### 8.1 三 P1 关闭状态

| P1 | 状态 | 结论 |
|---|---|---|
| P1-1 重试幂等 | **关闭** | 方法级门已落地；grep 审计无「非幂等路径可重试」漏洞（见 8.2） |
| P1-2 STEP 导入闭环 | **未关闭**（返工已收敛） | 文档视图清空已接，但回调未按格式分支（DXF/IGES 也会清空并谎报内核更新），且 `geometryRevision: 0` 不保证交付探测重探（见 8.3） |
| P1-3 图纸 SVG 预览 | **关闭** | data-URI `<img>` 预览，非 HTML 注入，测试断言前缀+`<svg`；仅余 P3 小项（见 8.4） |

**原判定「有条件通过」不变**；剩余放行条件由三项收敛为 **P1-2 的两点返工**（8.3 的 (a)(b)），以及 P1-3/原有 P2 的跟进。

### 8.2 P1-1 复核：重试路径 grep 审计（无漏洞）

- 门：`errors.ts:558-566`——`fetchGuarded` 实际重试次数 = `isIdempotentHttpMethod(method)`（GET/HEAD/OPTIONS）**或**显式 `idempotent===true` 时才取 `requestedRetries`，否则 0；重试循环唯一位于 `errors.ts:605-607`。
- `mcpClient.ts:242-250,257,273-274`：仅 `initialize/tools/list/resources/list/prompts/list/ping` 传 `retries=this.retries, idempotent=true`；**`tools/call` 恒 0 次**（冒烟验证 `mcpClient.test.ts:276-307`：callTool 网络失败 1 次调用、tools/list 重试 1 次）。
- `endpoints.ts:526-535`：`retries: method === "GET" ? this.retries : 0`，POST/DELETE 全部 0；所有 `AetherApi` 调用都显式传 `method`（`postJson`/`postRaw`="POST"、anchors DELETE、其余 GET）。
- 全仓 `grep retry|retries`：除上述两处传参与 `fetchGuarded` 内部，无其它重试/定时重放逻辑；`backendClient.ts:239` 为单次 `fetch`，无重试。`fetchGuarded` 的 `method` 在类型上必填，两处调用点均传，`isIdempotentHttpMethod(undefined)` 的 GET 默认值不构成可达漏洞。
- 新增测试：`errors.test.ts:148-200`（POST 不重试 / opt-in 幂等 POST 可重试 / 方法分类）3 条、`mcpClient.test.ts:276-310` 2 条。**判定：关闭。**
- 文档残留（P3）：`errors.ts:551-557` 旧 JSDoc 仍写「the request never reached the kernel」且已错位到 `isIdempotentHttpMethod` 上方；`mcpClient.ts:24` 头注释未提方法级门；`endpoints.ts:530` 注释写 "GET/HEAD" 但代码仅 GET。

### 8.3 P1-2 复核：不可关闭（两点返工）

已闭环部分：`WorkbenchRuntime.tsx:190-217` 先 `useCadStore.setState` 清 `sourceCode/parameters/steps/activeStepIndex/activeDecodedMesh/activeDecodedMeshStepIndex/selectedFaceIds/hoveredFaceId/lastError`，再 `connectBackend()`，toast 改为「旧文档视图已清空并重新连接」；`WorkbenchRuntime.tsx:230` 已把 `handleImported` 传给 `ImportWizard`。这部分有效。

**(a) 回调未按导入格式分支 → DXF/IGES 导入也清空文档并谎报内核更新（诚实性/数据丢失）**
`ImportWizard.tsx:180` 对所有格式调用 `onImported?.(format, result)`；`WorkbenchRuntime.tsx:190` 的 `handleImported = useCallback(() => …)` 丢弃了 `(format, result)` 并无条件清空。但 DXF/IGES 的内核语义是 `workspace_effect: "none…"`（`crates/aether-mcp/src/tools.rs:1886,2019`，`summarize.ts:187/232` 也按 none 展示，向导自身显示「工作区未修改」`messages.ts:123`）。结果：导入一张 DXF/IGES 草图会清空用户当前源码/快照/选择（而内核工作区没变），且 toast 声称「内核工作区已更新」——与向导结果和内核声明互相矛盾，属 G-7 假陈述 + 状态失步（编辑器空/内核仍是旧程序）。修法：`handleImported(format, result)` 仅在 `format==="step" && result.activated !== false` 时执行 reset；DXF/IGES 只 toast「仅返回摘要，工作区未修改」，不动文档视图。

**(b) `geometryRevision: 0` 非单调 → 交付探测可能复用导入前的旧结果（原 P1-2 症状残留）**
`WorkbenchRuntime.tsx:205` 把 `geometryRevision` 置 0（非 +1）；`connectBackend()` 不 bump revision（`cadStore.ts:404-422` 只改 backendStatus）。交付探测签名=`${geometryRevision}|${mockMode}|${ap242}`（`DeliveryPanel.tsx:174`），复用判定只看签名相等（`deliveryCapabilityStore.ts:131-137`）。场景：先在 rev 0 打开过交付中心（探测结果为「没有已求值实体」，store 记住 `0|0|1`）→ 导入 STEP（revision 仍 0）→ 再开交付中心：签名相同且 mode=ready → **不再探测**，仍显示「先求值或导入」——与已导入实体矛盾。修法：`geometryRevision: useCadStore.getState().geometryRevision + 1`（或导入后清 `useDeliveryCapabilityStore`/强制 `signature=null`）。

**(c) 无测试**：`integration.test.tsx` 4 条测试不含导入；`ImportWizard.test.tsx` 未传 `onImported`。返工时应补：STEP 导入 → store 清空 + revision 递增 + toast；DXF/IGES 导入 → store 不被清空、toast 不谎报（可用 fake `readFile` + fetch mock）。

**判定：P1-2 不可关闭**；返工范围已收敛为 (a)(b)(c)，预计小补丁。注：`docs/GUI_OVERHAUL_REPORT.md` 已把 G6 P1×3 记为「已修 → 复审」，需在 P1-2 返工后同步该行措辞。

### 8.4 P1-3 复核：关闭（附 P3 小项）

- 实现：`DeliveryPanel.tsx:67` `PREVIEWABLE_KINDS={hlr_svg,drawing_svg}`；`:264-285` `handlePreview` 走 `apiClient.exportKind(kind)`（与下载同路由：`/api/export/{hlr_svg,drawing_svg}`）；`:558-570` 预览按钮（`disabled` 跟随可用性）；`:588-611` 预览区；`:598-602` `src="data:image/svg+xml;charset=utf-8,${encodeURIComponent(content)}"`——无 `dangerouslySetInnerHTML`、无 `srcDoc`，SVG 仅作为 `<img>` 资源（脚本不执行）；失败走 `describeAetherError` 文案（不崩）。
- 文案：`messages.ts:88-92,193-197`「预览即内核返回的 SVG 原始字节（与下载文件一致，未做二次渲染）」。测试 `DeliveryPanel.test.tsx:285-317` 断言 data-URI 前缀与解码后 `<svg`；定向跑绿。
- P3 小项（不阻断）：① `kind as never`（`:271`）类型逃逸，应 `as ExportKind`；② `/** Props … */` 注释错位到 `PREVIEWABLE_KINDS`（`DeliveryPanel.tsx:65-67`）；③ 预览不随几何变化/新探测失效，改模型后旧 SVG 仍留屏；④ `hlr_svg` 下载走 MCP bundle、预览走 HTTP 路由（同工具同通道、同状态字节应一致），「与下载文件一致」宜改「同一导出通道的原始字节」；⑤ 仅测 `drawing_svg`，`hlr_svg` 预览无测试。

### 8.5 剩余 P2（相对 §④；`1a26daf` 未触及对应代码，全部仍开放）

1. **P2-1 探测中取消卡死 probing**：`DeliveryPanel.tsx:176-227` cleanup 后丢弃结果、`deliveryCapabilityStore.ts:131-137` 把 `probing` 视为可复用（探测中输入零件名/切语言可触发）。
2. **P2-2 零字节假成功回执**：`endpoints.ts` 的 `safeResponseText`（`errors.ts:612-618`）吞响应体读取异常 → 图纸导出可能显示「导出完成 0 B」。
3. **P2-3 缺 result 被判 live**：`mcpClient.ts:482-507` + `errors.ts:402`。
4. **P2-4 JSON-RPC error 返回 `supported:false`**：`mcpClient.ts:469-479` 与 refusal 语义冲突。
5. **P2-5 `AetherErrorKind:"degraded"` 死变体**：`api/` 下仍无构造点。
6. **P2-6 报告计数**：`WP-G6/REPORT.md` 未更新（仍 42 测试/32 文件/≈4500 行/13→14 路由/ImportWizard 446）；`GUI_OVERHAUL_REPORT.md` 新写「G6 +45 测试」实际 **48**（10+12+7+5+6+4+4）。
7. **P2-7 写域扩权**：`features/import/**`、`lib`×3 超出 plan §5 G6 写域；`1a26daf` 的集成已实际使用 `features/import`（事实追认），建议在 plan/REPORT 记录。
8. **P2-8 未测分支**：probe 两源冲突 `unknown`（`probe.ts:275-287`）与无字节无原因 `unknown`（`:87-94`）仍无测试；错误归一化缺 400/429；AP242=false 路径未测；新增 `hlr_svg` 预览、导入回调亦未测（见 8.3c）。
9. **P2-9 死导出**：`MCP_PROTOCOL_FALLBACK`（`mcpClient.ts:54`）、`asExportError`、`importRoutePath`、`refusalEntry`/`deliveryErrorStatus` 仍仅声明/重导出。
10. **P2-10 本地错误后重试旧文件**：`ImportWizard.tsx` 未清 `lastBytes`，ErrorState 重试会跑上一个成功文件。
11. **P2-11 `drawing_svg` 回执 channel 误标 `drawing_dxf`**：`endpoints.ts:116-121`、`delivery/types.ts:65-70`。
12. **P2-12 头部 live 徽标 / refused 未附「未修改」**：`DeliveryPanel.tsx` 探测完成即 `live`（全通道 refused 时仍绿）。
13. **新增 P2-13**：集成层 `WorkbenchRuntime.tsx:210-211` 新写入硬编码中文 toast，与 D-051 i18n 策略不一致（Lead 集成层，建议并入 i18n）。
14. **新增 P3-14**：8.2 的注释残留与 8.4 的 P3 小项。

**⑧ 小结**：P1-1、P1-3 可关闭；P1-2 **不可关闭**（DXF/IGES 误清空+谎报、revision 回 0 不保证重探、无测试）。原判定「有条件通过」保持不变，剩余阻断条件 = P1-2 返工；P2 清单无新增阻断项。

---

## ⑨ P1-2 返工复审（commit `4cb334e`，2026-12-09 02:05）— P1 三项全部关闭

> 只读复核（按要求未跑 `vite build`/`cargo`；`4cb334e` 不重建 dist，作者注明门禁跑在 `1a26daf` bundle 上）。
> 实测：`tsc --noEmit` **exit 0**（0 行）；定向 `vitest run src/integration src/features/{delivery,import,diagnostics,capabilities} src/api` = **8 文件 / 54 用例绿**；全仓 `vitest run` = **64 文件 / 537 用例绿，exit 0**（与作者声明一致）。

**判定：P1-2 可判关闭。** 三点返工逐项核销：

- **(a) 不再“任何格式触发重置”**：新增纯函数 `importWorkspaceEffect(format,result)`（`WorkbenchRuntime.tsx:70-78`）——`format!=="step"`→`"none"`；STEP `activated===false`→`"importedOnly"`；其余→`"activated"`。`handleImported(format,result)`（`:209-250`）只在 `"activated"` 分支进 reset（`:232` 是唯一 `useCadStore.setState` 重置点），`"none"/"importedOnly"` 直接返回并 toast 真实语义（`:220-231`：「DXF/IGES 导入仅生成摘要，内核工作区未修改」「内核导入了文件但未将其激活…文档保持不变」）。**复核结论：无任何格式可绕过分支触发重置**——`ImportWizard.tsx:180` 只调用 `onImported?.(format,result)`，全仓无第二处 `onImported` 消费方/重置点（grep `useCadStore.setState` 在 import/integration 内仅 `:232`）。
- **(b) revision/探测缓存一致**：reset 时 `geometryRevision: previous.geometryRevision + 1`（`:241`，单调，与 cadStore 其它 evaluate 路径的 +1 语义一致），并 `useDeliveryCapabilityStore.getState().reset()`（`:243`，清 `signature/mode/availability/receipts`）后才 `connectBackend()`。交付探测签名 `${geometryRevision}|mock|ap242`（`DeliveryPanel.tsx:174`）+ `canReuseProbe` 只比签名（`deliveryCapabilityStore.ts:131-137`）——revision 必变且缓存已清，**不再存在导入前旧探测被复用**的路径；G6 侧未发现其它以 `geometryRevision` 为键的缓存（capabilities/diagnostics 均不缓存探测）。
- **(c) 测试**：`integration.test.tsx:96-110` 新增 2 条覆盖 `step(true/undefined/false)`→`activated/activated/importedOnly` 与 `dxf/iges`→`none`（integration 由 4→6 条）。残留 P3：`handleImported` 的分支行为本身（DXF/IGES 不写 store；activated STEP 清空+revision+1+探测 reset）仍无端到端断言，建议补一条 mock `fetch` 的 runtime 测试；`activated` 缺省按 `activated` 处理的假设（内核 raw-body 恒 true，类型上可选）也宜在测试中钉住。

**复核发现**：无新增 P1；`importWorkspaceEffect` 为纯函数、不可达 `format` 之外输入（`ImportFormat` 三值闭合）。报告侧：`GUI_OVERHAUL_REPORT.md` 已把全仓测试数更新为 537，但 **G6 行仍写“+45 测试”**（G6 实际 48：errors 10 + mcpClient 12 + endpoints 7 + capabilities 5 + delivery 6 + import 4 + diagnostics 4）——原 P2-6 仍未清；`WP-G6/REPORT.md` 未更新（仍 42/32 文件/≈4500 行/13→14 路由）。

**剩余 P2（相对 §8.5，`4cb334e` 未触及）**：仍开放 P2-1～P2-7、P2-9～P2-13 及 P3-14（探测中取消卡死 probing、零字节假成功回执、缺 result 判 live、JSON-RPC error 返回 `supported:false`、`degraded` 死变体、报告计数、写域扩权[已被集成事实追认]、未测分支[import 映射已测、端到端仍未测；probe 冲突/无字节/400/429 仍缺]、死导出、本地错误重试旧文件、`drawing_svg` channel 误标、头部 live 徽标/refused 未附「未修改」、集成层硬编码中文 toast、注释残留）；无新增阻断项。

**⑨ 小结**：P1-1、P1-2、P1-3 **全部关闭**；原「有条件通过」的放行条件已满足，建议 Lead 在 R1/合并记录中升级为「通过（P2 跟进）」。本次只读复核未改代码；本文件仅追加本节。
