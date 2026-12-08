# WP-G6 · 交付面板 / 导入向导 / 诊断中心 / 能力面（MCP 客户端）— 交付报告

| 项 | 值 |
|---|---|
| 工作包 | WP-G6（Phase 17 GUI 深度重构 · W3） |
| 状态 | **完成**（G6 路径 `tsc --noEmit` 0 错；G6 测试 **42/42 绿**；全树仍有并行 WP 的失败，均非本 WP 写域，见 §⑨） |
| 日期 | 2026-12-08 |
| 基线 | `master@7a9e579` + `G0@5a948c9`（本 WP 未 commit） |
| 写域 | `src/api/{mcpClient,errors,endpoints}.ts`（新）、`src/features/{capabilities,delivery,import,diagnostics}/**`（新）、`src/lib/{featureMessages,fileDownload,clipboard}.ts`（新）、`docs/evidence/gui_waves/WP-G6/**` |
| 依据 | `docs/GUI_OVERHAUL_PLAN.md` §3 D-048/§5 WP-G6/§7 G-7/§9；`docs/evidence/gui_research/05_kernel_capability_matrix.md`（主依据）；`docs/evidence/gui_waves/WP-G0/REPORT.md`；`docs/CAPABILITY_SCOPE.md`；`crates/aether-app/src/server.rs`、`crates/aether-mcp/src/{server,tools,honesty}.rs`（只读核对） |
| 规模 | 新增源文件 **32** 个；非测试源码 **≈4,500 行**（含 JSDoc/契约注释）；新增测试 7 文件 / **42 条** |

---

## 0. 摘要（给 Lead 的 8 行）

1. **`/api/mcp` 29 工具的真实客户端**：`mcpClient.ts` 实现 `initialize` / `tools/list` / `tools/call`；JSON-RPC 2.0 语义完整（`jsonrpc/id/method/params`、`error{code,message,data}`）；**内核即使 JSON-RPC error 也回 HTTP 200，客户端一律解析 body 判断**；`AbortSignal.timeout`（含旧 jsdom fallback）+ 调用方取消 + 仅网络错误单次重试 + in-flight 去重。
2. **错误归一化**：`AetherError` 六 kind（`http|jsonrpc|transport|timeout|refused|degraded`）+ `status/path/method/retryable/userMessageKey/reason/hint/detail/payload`；HTTP 501/409/422 与 JSON-RPC error 统一映射；**refused（501 / `supported:false`）被显式建模为"不支持（原因）"，不是崩溃**。
3. **14 条 HTTP 路由全部 typed**：health、evaluate、anchors×3、snapshot binary、exportKind（10 kind）、scan、drawing/summary、import step/dxf/iges、mcp 原始 envelope。
4. **`<CapabilitiesPanel/>`**：启动 `initialize + tools/list`，29 工具按 6 分面（建模/检查/交付/装配/逆向/辅助）分组；名称/描述/必填参数全部来自服务端 `inputSchema`；搜索 + 分面 + 只读参数表；失败 ErrorState + 重试（**无本地硬编码回退**）。`/api/health` 只显示 `status/kernel`；构建语义为标注"静态说明"，**不推断当前构建**。
5. **`<DeliveryPanel/>`**：8 项交付物；**先探测后启用**（MCP 导出回执 + `/api/drawing/summary` 双源）；STEP/STL 恒可用，IGES/HLR/图纸类按句柄归属显示 `refused + 内核原因` 并禁用；会话内记忆（按 geometryRevision 签名）；任一次实测拒绝（含 HTTP 501）即永久禁用该项；回执显示**实测 schema / bytes / channel / 耗时 / PMI / 下载状态**；`请求 AP242 ≠ 实测 schema` 显式降级标注。
6. **`<ImportWizard/>`**：`.stp/.step/.igs/.iges/.dxf` → 对应端点（STEP 原始字节；DXF 在带容差参数时走 JSON body 形式，因为原始 body 形式会忽略容差）；结果含 bbox/面积/实体计数/`degraded_reason`（Z 投影、type126 未转换、bbox 含控制多边形）/未转换项；**明确"导入仅提供摘要"**：STEP 产生真实 B-Rep 句柄但**无特征树**，DXF/IGES `workspace_effect: none`；422 拒绝显示 refused + 原因 + "工作区未修改"，坏文件显示可复制错误。
7. **`<DiagnosticsPanel/>`**：聚合 `cadStore.lastError` + API/MCP 自动上报的 `AetherError` + 导出/导入回执；行内六态徽标、详情（原始 payload 截断 4000 字符）、复制、重试动作；顶部**六态诚实性图例**（label 来自 `contracts.STATUS_LABEL_KEYS`）；新条目经 G0 `useToast` 播报（refused/degraded=warning，真错误=error，回执=success）。
8. **六态契约同步（Lead 2026-12-08 通知）**：`StatusKind` 6 态已接入——各面板状态词改用 `STATUS_LABEL_KEYS`（不再自建映射）；能力面板新增"已知能力边界（静态，来源 05 §4–§6）"：`aether-fea`/装配·BOM/标准件 63 行/钣金展开 = **library-only**；`MCP resources/read·prompts/get`、3DXML/Parasolid/JT/OBJ、面/边测量 = **absent**；**不映射成 refused**。

---

## 1. 交付物清单与职责

### 1.1 API 层（新 3 文件，未改 `backendClient.ts`）

| 文件 | 行 | 职责 |
|---|---:|---|
| `src/api/errors.ts` | 710 | `AetherError` + 六 kind 归一化；HTTP/JSON-RPC/transport/timeout 映射；MCP 诚实信封分类（`supported:false`→refused）；**guarded fetch**（deadline + 取消 + 仅网络错误 1 次重试）；错误观察者（供诊断中心自动聚合）；`severityForStatus` 六态映射 |
| `src/api/mcpClient.ts` | 517 | `/api/mcp` 客户端：`initialize()`（握手并缓存，失败清缓存供重试）、`toolsList()`（逐条校验 name/description/inputSchema，不合法即报错，不做静默过滤）、`callTool<T>()`（成功/降级/`supported:false`/JSON-RPC error 四种结果归一化，仅 transport/HTTP/timeout 抛出）；in-flight 去重键 = method + 稳定序列化 params |
| `src/api/endpoints.ts` | 801 | 14 条路由 typed 函数；`ExportedFile` 回执（bytes/contentType/channel/schema/schemaError/schemaSource/routeNote/durationMs）；`parseStepFileSchema()` 从返回字节实测 FILE_SCHEMA；import 原始字节 / DXF JSON 形式；`drawingSummary()`、`scan()`、`mcp()` 原始 envelope |

> **未修改**：`backendClient.ts`（仅 `import type FetchLike` 与 `decodeMeshPacket`，复用而不再造解码器）、`cadStore.ts`、`App.tsx`、`layout/**`、`commands/**`、G0 文件、`package.json`（0 新依赖）、`dist/`、清单。

### 1.2 能力面 `src/features/capabilities/`

| 文件 | 行 | 职责 |
|---|---:|---|
| `CapabilitiesPanel.tsx` | 435 | 面板主体：来源徽标（live=服务端实时 tools/list）/健康/握手中断提示/六态图例/静态构建说明；搜索 + 六分面；工具行（name/描述摘要/必填 chip/`unknown`"仅声明"徽标）；展开只读参数表（Table：参数/类型/必填/说明）；**静态能力边界段（library-only / absent）**；loading Skeleton / ErrorState+重试 |
| `grouping.ts` | 259 | 29 工具→六分面的**分类表**（不是清单：清单永远来自 `tools/list`；未知工具按关键词归类，绝不丢弃）；`requiredParameters` / `parameterRows`（严格照 inputSchema，缺 description 不补造）；`CAPABILITY_BOUNDARIES`（7 条静态边界，含证据引用） |
| `messages.ts` | 165 | 面板本地 zh/en 词条（typed 全量镜像） |

### 1.3 交付面 `src/features/delivery/`

| 文件 | 行 | 职责 |
|---|---:|---|
| `DeliveryPanel.tsx` | 710 | 导出中心：探测状态、阻塞说明、参数区（part_name 文本、AP242 复选框、**精度不可调原因**）、8 项导出行（状态/通道/原因/hint/按钮）、回执历史（最近 3 条：文件名/字节/实测 schema/通道/耗时/PMI/schema 请求/下载状态/复制）、ErrorState+重试 |
| `probe.ts` | 296 | 可用性探测：`aether_export_manufacturing_bundle` 回执→制造通道矩阵（bytes 存在=live；无 bytes+内核原因=refused；两者皆无=unknown）；`/api/drawing/summary`→图纸三通道；两源冲突时**显式 unknown**（不选乐观值）；mock/no-solid 全局阻塞 |
| `exportKind.ts` | 228 | 单次导出执行与**实测回执**：MCP 路径用工具回执的 schema/schema_error/bundle/bundle_info/unavailable（AP242 开关真实生效）；HTTP 图纸路径客户端实测字节；STEP schema 不匹配→`warning:"schema-mismatch"`；下载用 Blob（jsdom 下返回 false 并诚实提示） |
| `deliveryCapabilityStore.ts` | 137 | 会话记忆：probe 结果按 `geometryRevision|mock|ap242` 签名缓存；`markKind()` 让实测拒绝当场禁用该项；回执上限 8 |
| `types.ts` | 177 | `DeliveryKind`/8 项元数据/六态可用性/ProbeEvidence/ExportReceipt |
| `messages.ts` | 206 | 本地 zh/en 词条 |

### 1.4 导入面 `src/features/import/`

| 文件 | 行 | 职责 |
|---|---:|---|
| `ImportWizard.tsx` | 446 | 文件选择（accept 白名单）→ 读字节 → 对应端点；reading/importing/success/refused/error 五态；STEP/DXF/IGES 结果视图、复制原始响应、重试、重置；`readFile`/`onImported` 注入点 |
| `summarize.ts` | 251 | 将 STEP/DXF/IGES 响应转成诚实字段列表：`degraded_reason` 原文、`workspace_effect`、skipped/unmatched、null→"—" |
| `detect.ts` | 47 | 扩展名→端点（.stp/.step / .dxf / .igs/.iges），未知扩展名本地拒绝 |
| `messages.ts` | 190 | 本地 zh/en 词条 |

### 1.5 诊断中心 `src/features/diagnostics/`

| 文件 | 行 | 职责 |
|---|---:|---|
| `DiagnosticsPanel.tsx` | 366 | 聚合视图 + 六态图例 + 条目行（时间/来源/状态徽标/摘要）+ 展开详情（原文 + 原始 payload 截断 + 复制 + 重试）+ 新条目 Toast |
| `diagnosticsStore.ts` | 174 | 200 条环形日志；**自动订阅 `api/errors.ts` 的 error 观察者**（任何 API/MCP 失败无需面板记得捕获）；`recordDiagnostic` 供 delivery/import 记录回执与拒绝 |
| `messages.ts` | 119 | 本地 zh/en 词条（含 library-only/absent 图例） |

### 1.6 共用小工具 `src/lib/`（新 3 文件）

| 文件 | 行 | 职责 |
|---|---:|---|
| `featureMessages.ts` | 75 | 本地词条工厂：zh 为 key 真源、en 强制全量镜像（漏译=编译错）、复用 G0 `useLocale`/`interpolate` |
| `fileDownload.ts` | 52 | UTF-8 字节数、`formatByteSize`、Blob 下载（jsdom 安全降级） |
| `clipboard.ts` | 37 | 剪贴板复制（navigator.clipboard → execCommand fallback，永不抛错/不谎报成功） |

---

## 2. `mcpClient` 契约（含错误语义表）

### 2.1 请求/响应形状（实测自 `crates/aether-mcp/src/server.rs`）

```text
POST /api/mcp
{ "jsonrpc":"2.0", "id": <number>, "method": "initialize|tools/list|tools/call",
  "params": {} | { "tools": ... } | { "name": "...", "arguments": {...} } }

HTTP 200 + { "jsonrpc":"2.0", "id":…, "result": {…} }
HTTP 200 + { "jsonrpc":"2.0", "id":…, "error": { "code":-32000|-32601, "message":"…", "data":… } }
HTTP 400 + { "error":"Invalid JSON-RPC body: …" }        ← 只有请求体坏才不是 200
```

### 2.2 `McpResult`（`tools/call` 归一化结果）

| 字段 | 含义 |
|---|---|
| `isError` | JSON-RPC 层失败（工具 dispatch 错误）。**不是** refused |
| `content: McpContentBlock[]` | 服务端 `content[{type:"text"|"image",…}]` |
| `payload: T \| null` | 工具 payload（result 去掉 content），供面板读结构化字段 |
| `supported` | 诚实信封 `supported`；`false` = 内核明确拒绝 |
| `statusKind` | `live / degraded / refused / unknown` 的六态子集 |
| `degraded/ reason/ hint` | `status:"degraded"` 与拒绝原因 |
| `error?` | `isError` 时的 `AetherError(kind:"jsonrpc")` |
| `refusal?` | `supported:false` 时的 `AetherError(kind:"refused")`（含 reason+hint） |
| `raw` | 原始 result（诊断 payload） |

### 2.3 错误语义表（`AetherError.kind`）

| 触发 | kind | status | retryable | UI 呈现 |
|---|---|---|---|---|
| fetch 抛网络错误（重试耗尽后） | `transport` | null | **true** | 错误 + 可重试 |
| 超时 / 调用方 abort | `timeout` | null | false | 错误（`aborted` 标记取消） |
| JSON 响应不可解析 | `transport` | 200 | false | 错误（解析失败） |
| HTTP 501（通道无字节） | `refused` | 501 | false | **"不支持（内核原因）"** |
| HTTP 409（状态冲突 / 显式拒绝） | `refused` | 409 | false | "不支持（原因）" |
| HTTP 422 + 内核 `hint`（仅 import 路由 = `supported:false` 分支） | `refused` | 422 | false | "不支持（原因）" |
| HTTP 422 无 hint（求值/图纸/导入解析失败） | `http` | 422 | false | 错误 |
| HTTP 502（导出工具失败） | `http` | 502 | false | 错误 |
| HTTP 400/404/413/431 | `http` | 对应 | false | 错误 |
| HTTP 429 / 其它 5xx | `http` | 对应 | true | 错误 + 可重试 |
| HTTP 200 + `error{code}` | `jsonrpc` | 200 | false | 错误（code/data 展开） |
| MCP result `supported:false` | `refused` | null | false | "不支持（原因）" |
| MCP result `status:"degraded"` | `degraded` | null | false | 警告 + 后端 reason |

**四/六态映射**：`refused→refused`、`degraded→degraded`、其余（timeout/transport/http/jsonrpc）→**`unknown`**（未结算，灰色，绝不显示为绿）。

### 2.4 传输行为

- 超时：优先 `AbortSignal.timeout(ms)`（默认 30 s，面板/测试可覆盖），无该 API 时 `AbortController + setTimeout` fallback；`DOMException TimeoutError/AbortError` 都归一化为 kind `timeout`。
- 取消：`callTool/toolsList/initialize` 接受 `signal`；取消错误标 `aborted:true`，不重试。
- 重试：默认 `retries=1`，**仅 `transport`（网络）错误**；HTTP/JSON-RPC/timeout 一律不重试（重试只会重复"已明确拒绝"的答案）。
- 去重：相同 `tools/call` name+arguments（或 `tools/list`）的并发请求共享一次往返；带自定义 signal/timeout 的调用不参与去重。
- 握手缓存：`initialize` 成功缓存；失败清缓存，让 UI 重试是真的重试。

---

## 3. 能力面板：数据来源与六态映射

### 3.1 数据来源（逐项标注）

| 区块 | 来源 | 备注 |
|---|---|---|
| 工具清单（名称/描述/inputSchema/required） | **`POST /api/mcp` → `tools/list` 实时响应** | 无硬编码清单、无静态 fallback；`toolsList()` 对每条做结构校验，非法即 ErrorState |
| 协议/服务端信息 | `initialize` 的 `protocolVersion` / `serverInfo` | 握手失败显示 `unknown` 徽标 + 原因，不伪造版本 |
| 内核健康 | `GET /api/health` 的 `status` / `kernel` | 只有这两个字段；**不推断构建类型/版本** |
| 构建语义 | 静态说明（产品默认 OCCT / analytic 为库级 `--no-default-features`，CAPABILITY_SCOPE） | 明确标"静态说明，非实时探测" |
| 已知能力边界（7 条） | 05 报告 §4–§6 静态证据 | 明示"非 tools/list"；`library-only` / `absent` 六态标注 |

### 3.2 六态映射（本 WP 实际使用）

| 状态 | 本 WP 落点 | 证据/含义 |
|---|---|---|
| `live` | 能力面板来源徽标（tools/list 实测成功）；交付回执（内核真实产出字节）；导入成功且无降级 | 真实响应 |
| `degraded` | 交付回执 `请求 AP242 ≠ 实测 schema`；导入 `degraded_reason`；MCP `status:"degraded"` | 后端声明了回退/限制，必须显示 reason |
| `refused` | 导出通道按句柄归属不可用（IGES/HLR/图纸）；导入 422+`supported:false`；MCP `supported:false` | 内核原因原文 + hint + "未修改"语义 |
| `library-only` | 静态边界：`aether-fea`、装配/BOM/干涉/DOF、aether-standards 63 行、钣金展开 | 有实现与测试、产品 HTTP/MCP 不可达 |
| `absent` | 静态边界：MCP `resources/read`·`prompts/get`、3DXML/Parasolid/JT/OBJ、面/边距离/夹角/半径测量 | 代码层不存在；不得用 refused/unknown 冒充 |
| `unknown` | 每个工具行的运行时能力（仅声明未调用）；未探测通道；no-solid/mock/transport 阻塞 | 灰色，禁止当绿 |

> 工具**清单**是实时的；工具**运行时状态**只声明不调用（避免副作用），所以逐项为 `unknown`。能力面板不调用任何工具。

---

## 4. 导出可用性探测矩阵（kind × 句柄归属 × 行为）

**探测双源**：① MCP `aether_export_manufacturing_bundle`（回执有 `bundle`/`unavailable`/`schema`）② `POST /api/drawing/summary`（图纸前置）。面板挂载即探测，`geometryRevision` 变化（求值/导入）自动重探；同一签名复用会话记忆。

| 面板项 | bundle channel | 路由/来源 | 产品默认（OCCT）行为 | 面板处置 |
|---|---|---|---|---|
| STEP | `stp` | MCP bundle（HTTP 路由也可） | 有已求值实体即 **live**；schema 实测回读 | 按钮启用；回执显示实测 schema |
| STL | `stl` | MCP bundle | 恒 live（ASCII STL，来自交付网格） | 启用 |
| IGES | `igs` | MCP bundle | **analytic-owned 才 live**；OCCT-owned → `unavailable["igs"]` | `refused` + 内核原因，**按钮禁用** |
| HLR SVG | `hlr_svg` | MCP bundle | 同上（analytic-only） | 同上 |
| HLR DXF | `hlr_dxf` | MCP bundle | 同上（analytic-only） | 同上 |
| 图纸 DXF | `drawing_dxf` | `POST /api/export/drawing_dxf`；前置 `drawing/summary` | 需已求值 + analytic-owned + `@param`/sketch distance 尺寸源；否则 409 | summary 200→live；409→`refused` + 内核原因；按钮禁用 |
| 图纸 SVG | 同上（专用路由） | `POST /api/export/drawing_svg` | 同图纸 DXF 前置 | 同上（同一探测结果） |
| 图纸摘要 JSON | `drawing/summary` | `POST /api/drawing/summary` | 同图纸前置 | 200→live（下载 JSON）；409→refused |
| ~~`dxf`（钣金展开）~~ | `sheetmetal_dxf` | 不提供按钮 | 固件恒空（无板厚/折弯属性） | **不出现按钮**（无可用能力就不给假入口） |

附加规则：
- **首次失败即永久禁用**：任何一次实测 `refused`（含导出时才发现）→ `markKind()` 写回会话矩阵，按钮禁用 + 行内可见原因 + 行级 `title`。
- **冲突不乐观**：summary 说 live 而 bundle `drawing.available:false` 时，图纸三通道标 `unknown` 并拼接双方原因。
- **阻塞语义**：无已求值实体 → 全部 `unknown`（"先求值或导入"）；mock 模式 → 全部 `unknown`（不伪造文件）；transport/JSON-RPC → ErrorState + 重试探测。
- **本次会话记忆键**：`geometryRevision|mockMode|use_ap242`；几何变化自动重探，参数（零件名）不影响探测。

---

## 5. 回执字段与诚实提示

`POST /api/export/:kind` **不返回 JSON 回执**（实测 `server.rs:250-331`：成功 = 原始 text/SVG 字节；失败 = JSON `{error}`）；因此回执分两路测量：

1. **制造类（MCP 工具路径，面板实际使用）**：`aether_export_manufacturing_bundle.result` 自带 `schema`（服务端从 `FILE_SCHEMA` 实测回读）、`schema_error`、`bundle_info`、`unavailable`；`bytes` 由客户端对回传字节实测。
2. **图纸类（HTTP 路径）**：`bytes`/`contentType` 客户端实测；该格式无 schema 概念，**显示"无（该格式没有 schema 声明）"而不是编造**。HTTP STEP 路由固定 `use_ap242=true`（`server.rs:289`），因此面板 STEP 走 MCP 才能让开关真实生效。

`ExportReceipt` 字段：`filename / bytes / schema / schemaError / channel / contentType / durationMs / requestedAp242 / pmiEntityCount / source(mcp|http) / warning / downloaded / content(仅诊断截断用)`。

诚实提示：
- STEP 回执无 `FILE_SCHEMA` → `schema:null` + `schemaError`（原文"没有可读 FILE_SCHEMA"），绝不回填请求值；
- `use_ap242=true` 而实测 schema 非 AP242 家族 → `StatusPill degraded` + "请求的 schema ≠ 文件实测 schema / 请求 AP242，实测 …"；
- "精度"：`aether_export_manufacturing_bundle` 的 inputSchema 只有 `part_name`/`use_ap242`，**不显示假精度滑杆**；若未来 schema 声明 `precision`，显示"声明了但尚未接线"，不伪装生效；
- 浏览器下载：jsdom/受限环境无法下载时回执照常显示并提示"当前环境不支持浏览器下载（回执仍然有效）"；
- 任何通道**没有字节且内核没给原因** → `unknown`（"内核未返回该通道字节，也未说明原因"），不开绿灯。

---

## 6. 导入结果字段

| 格式 | 端点 | 结果字段（UI 实际展示） | 诚实标注 |
|---|---|---|---|
| STEP | `/api/import/stp`（alias `/step`） | handle、payload_bytes、representation、**schema（实测）**、schema_declaration、accuracy.kind、volume、surface_area、bbox、centroid、watertight、face_count、edge_count（或 `edge_count_unavailable_reason`）、activated | `degraded_reason` 原文；**"STEP 产生真实 B-Rep 句柄（可测量/可导出），但导入清空源码与构造快照 → 没有可编辑特征树"**；未激活时明写 |
| DXF | `/api/import/dxf` | profile_count、region_count、hole_count、area_mm2（闭式精确）、bbox、perimeter、extrusion_profile_count、entity/layer counts、acad_version、source_units、length_scale、skipped 计数 | `degraded_reason`（Z 投影/弦高）原文；**"只返回草图 profile 摘要，不生成可编辑几何（workspace_effect: none）"** |
| IGES | `/api/import/igs`（alias `/iges`） | curve/line/arc/nurbs(126 计数不转换)/composite/transformation 计数、bbox（含控制多边形时声明）、total_length、closed_loop_count、planar_profile_available、area（可为 null）、declaration_mismatch、skipped_entity_type_counts | 同 DXF；type126 未转换与 bbox 含控制多边形逐条显示 |
| 失败 | — | 422+`hint` → **refused**（原因+hint+"工作区未被修改"）；422 无 hint → ErrorState（原文可复制）；400/413 → ErrorState | 拒绝不是崩溃；错误详情可复制 |

导入请求形状：STEP/IGES 用**原始文件字节**（`application/octet-stream`，首字节非 `{`）；DXF 在调用方给出 `endpoint_tolerance_mm`/`chord_tolerance_mm`/`layers` 时改用 **JSON body（`dxf_base64`+参数）**——实测原始 body 形式固定用内核默认容差、忽略参数（`server.rs:666-675`），不这样做就是假接参。

---

## 7. 诊断中心结构

```
DiagnosticsPanel
├─ 头部：标题 + "{count} 条记录" + 清空
├─ 六态图例（STATUS_KINDS × STATUS_LABEL_KEYS，解释词条本地化）
└─ 列表（新→旧，最多 200）
   └─ 行：时间 / 来源 Badge / StatusPill(六态) / 摘要 / 展开按钮
      └─ 详情：原文 pre / 原始 payload（JSON 截断 4000 字符 + "已截断"注记）
               / 复制 / 重试（仅带 retry 动作的条目）
```

- **聚合来源**：① `cadStore.lastError`（合成 `source:"store"` 条目，status `unknown`，retry=syncWithBackend）；② `api/errors.ts` 观察者自动上报的 **API/MCP 失败**（无需面板捕获）；③ `recordDiagnostic(...)` 由交付/导入写入的**回执**与**拒绝**（带 retry 闭包）。API 层不会重复记录同一错误（builder 纯函数 + 单次 report）。
- **Toast 联动**（G0 `useToast`）：回执→`success`（有降级/警告→`warning`）；refused/degraded→`warning`；其余 error→`error`（assertive，`durationMs:0` 需手动关）；纯信息→`info`。**refused 绝不发 error toast**。
- 测试覆盖：聚合三类来源、六态图例、错误/拒绝 toast 等级、展开+复制+重试。

---

## 8. 测试清单（新增 42 条，jsdom + fetch mock）

| 测试文件 | 条数 | 覆盖 |
|---|---:|---|
| `src/api/errors.test.ts` | 7 | 501→refused（内核原因）、409 refused / 502 http、422 仅 import+hint 为 refused、JSON-RPC code/data 映射、`supported:false`→refused、degraded 分类、abort 归一化 + 观察者只报一次 |
| `src/api/mcpClient.test.ts` | 10 | initialize 请求形状/协议返回、tools/list 原文返回、callTool name/arguments/content/payload、HTTP200+JSON-RPC error→isError、`supported:false`→refused 结果、HTTP501→refused、timeout 不重试、caller AbortSignal→aborted、网络错误仅重试 1 次、in-flight 去重 |
| `src/api/endpoints.test.ts` | 7 | health 请求形状、exportKind 实测 schema/bytes/channel/filename/routeNote、缺 FILE_SCHEMA→schema null + schemaError、501→refused（reason 保留）、importStep 原始字节 POST、importDxf 带容差走 JSON body、drawingSummary 409 refused |
| `src/features/capabilities/CapabilitiesPanel.test.tsx` | 5 | 实时 tools/list 分组 + 健康 + initialize 调用、搜索/空态、**只读参数表**、ErrorState+重试（无硬编码回退）、静态边界 library-only/absent（不冒充 refused/unknown） |
| `src/features/delivery/DeliveryPanel.test.tsx` | 5 | 探测矩阵（STEP live / IGES+HLR+图纸 refused+原因+禁用）、点击 STEP 导出回执（实测 schema/bytes/channel/下载环境提示）、schema 请求≠实测降级标注、**真实 HTTP 501 图纸导出→refused+按钮禁用**、实测通道拒绝后会话内禁用 |
| `src/features/import/ImportWizard.test.tsx` | 4 | STEP 成功含 `degraded_reason` 原文 + workspace effect + schema 字段、422+`supported:false`→refused+工作区未修改+原因/hint、坏文件 ErrorState+可复制、DXF 降级原因/面积/profile 字段/workspace none |
| `src/features/diagnostics/DiagnosticsPanel.test.tsx` | 4 | 三类来源聚合 + 状态徽标、六态图例（含仅库级/未实现 + 6 个 pill）、新错误 error toast / 拒绝 warning toast、展开+复制 payload+重试动作 |

---

## 9. 实测命令与输出（本机 Node v24.21.0 / Windows 11 / MSYS bash）

```bash
# ① G6 路径类型检查（0 错，日志为空）
node pnpm.mjs --dir apps/workbench-ui exec tsc --noEmit --strict --jsx react-jsx \
  --target ES2022 --module ESNext --moduleResolution bundler \
  --lib ES2022,DOM,DOM.Iterable --skipLibCheck --allowImportingTsExtensions \
  --isolatedModules --resolveJsonModule --useDefineForClassFields \
  src/vite-env.d.ts <G6 源码 11 + 测试 7> \
  > docs/evidence/gui_waves/WP-G6/logs/tsc-g6.log    # 退出码 0，0 行输出
```

```bash
# ② G6 单测（42/42 绿）
node pnpm.mjs --dir apps/workbench-ui exec vitest run \
  src/api/errors.test.ts src/api/mcpClient.test.ts src/api/endpoints.test.ts \
  src/features/{capabilities,delivery,import,diagnostics}
#  Test Files  7 passed (7) · Tests  42 passed (42)
#  日志：logs/vitest-g6.log
```

```bash
# ③ 全树验证（并行 WP 仍有失败，均不在 G6 写域；以下为 2026-12-08 23:42 实测）
node pnpm.mjs --dir apps/workbench-ui exec tsc --noEmit
#   src/features/timeline/TimelineDrawer.test.tsx: setState 传入不完整对象（G4 写域）
#   → 日志 logs/tsc-full.log（0 条 G6 路径错误；G2 早前的 CommandLayer/Cube 错误已被其修复）
node pnpm.mjs --dir apps/workbench-ui exec vitest run
#   Test Files 1 failed | 50 passed (51) · Tests 7 failed | 420 passed (427)
#   失败：src/styles/token-contract.test.ts（G0 样式契约测试，7 条，G0 写域进行中）
#   通过：包含 G6 的 7 文件 / 42 条
#   → 日志 logs/vitest-full.log
```

```bash
# ④ 写域/质量自检 → logs/scope-quality.log
#   - 新增文件仅 G6 白名单路径；backendClient/cadStore/App/layout/commands/G0 文件无本 WP 改动
#     （git status 中 contracts/StatusPill/i18n/App 的改动来自 Lead/G0/G1 并行落地）
#   - 能力清单无静态 DEFAULT_TOOLS（production 0 处）；aether_ 仅出现在“分类表”
#   - package.json / lockfile / dist / prebuilt.integrity.sha256 0 改动
```

> 未执行（按任务约束）：`cargo build`、`cargo test`、`vite build`、dist/清单重建、截图验收（G7）。

---

## 10. 未接线 / 已知边界（诚实）

1. **能力面板不调用工具**：只展示 `tools/list` + 静态边界；DFM/装配/剖面/自愈/反编译/测量等 MCP 能力的**业务入口**属 P1/后续 WP，G6 不提供"点了也不知道会发生什么"的按钮。
2. **29 工具中仅导出/导入被面板实际调用**（交付/导入两个明确工作流），其余工具的状态保持 `unknown`（仅声明）。
3. **图纸预览（SVG 直渲染）未做**：本 WP 只提供导出与摘要 JSON；预览属图纸工作区（P1-4）。
4. **STEP 导入后的工作区刷新**：导入成功会清空内核源码/快照并激活新句柄，但 `cadStore` 现有契约没有对应 action（本 WP 禁改 store）。`ImportWizard` 暴露 `onImported` 供壳层刷新；**G7 需补一个 `refreshFromKernel()`/空源码语义**，否则时间线/参数面板可能显示上一份已失效的源码（交付面板会因 `geometryRevision` 未变而不自动重探）。已在 §⑪ 给出最小接线方案。
5. **导出探测的"会话记忆"是前端内存**，刷新页面即失效（不落 localStorage；不伪造持久化）。
6. **`resources/list` / `prompts/list` 声明但无 `read/get`**：能力面板以 `absent` 如实列出；未接线 MCP resources UI。
7. **多体/装配/钣金/标准件/FEA**：全部按六态静态边界展示，不提供产品入口（D-044 等）。
8. **i18n**：G0 `src/i18n/**` 冻结（本 WP 禁改），G6 文案使用 feature-local typed 字典（zh 真源 + en 全量镜像，漏译=编译错）。Lead 合并时可把各 `features/*/messages.ts` 平铺进 `zh-CN.ts`/`en.ts`（key 已按 `capabilities.*` / `delivery.*` / `import.*` / `diagnostics.*` 命名）。

---

## 11. 集成说明（G1/G7 用）

### 11.1 组件与挂载位置（**内容体**，不含 Panel chrome）

组件是面板**内容体**（G1 的 `PanelSlot.render` 外层已提供唯一标题行/尺寸）；均带 `h-full min-h-0 flex-col` 根节点与滚动区，直接放进 `PanelHost` 即可。

| 组件 | 导出 | 建议挂载 | 必需 props | 可选 props |
|---|---|---|---|---|
| `CapabilitiesPanel` | `features/capabilities` | 右侧检查器 tab「能力」或检查面板 | 无 | `api`/`mcp`（测试注入）、`className` |
| `DeliveryPanel` | `features/delivery` | 右侧检查器 tab「交付」/底部抽屉 | 无 | 同上 |
| `ImportWizard` | `features/import` | `文件 → 导入…` 打开的 `Dialog`（modal，`size="lg"`） | 无 | `api`、`readFile`、`onImported`、`className` |
| `DiagnosticsPanel` | `features/diagnostics` | 底部抽屉 tab「诊断」/状态栏 ⚠ 徽标打开 | 无 | `className` |

依赖：**必须在 G0 `ToastProvider` 内**（G0 `AppProviders` 已提供）；i18n 无需额外 Provider；六态 `StatusPill` 由 G0 提供。

### 11.2 面板注册示例（G1 `panelApi.ts` 的 `PanelSlot`）

```ts
{ id: "deliver.export",   titleKey: "deliver.export",   slot: "right", order: 30,
  icon: "Download", defaultSizePx: 360, minSizePx: 280, maxSizePx: 520,
  collapsible: true, defaultCollapsed: true, persistKey: "right.delivery",
  render: () => <DeliveryPanel /> }
{ id: "deliver.import",   titleKey: "menu.import",       slot: "bottom", order: 10, ... render: () => <ImportWizard /> }
{ id: "inspect.capabilities", titleKey: "deliver.capabilities", slot: "right", order: 40, ... render: () => <CapabilitiesPanel /> }
{ id: "deliver.diagnostics", titleKey: "deliver.diagnostics", slot: "bottom", order: 50, ... render: () => <DiagnosticsPanel /> }
```
（`titleKey` 若并入 `i18n` 时用 G0 已有 key；未合并前可由壳层用本地字典映射。）

### 11.3 跨 WP 接口

- **错误/诊断聚合**：其他 WP 任何 API/MCP 调用只要走 `src/api/{endpoints,mcpClient}.ts`，失败会自动进诊断中心；feature 级拒绝/回执请调用 `import { recordDiagnostic } from "../diagnostics"`（输入形状见 §7 / `diagnosticsStore.ts`）。
- **交付探测**：`probeDelivery()`/`useDeliveryCapabilityStore` 可被 G1 状态栏复用（例如显示"IGES 不可用"徽标）；`markKind` 可把任意实测拒绝写回。
- **导入回调**：`ImportWizard.onImported(format, result)` —— 建议 G7 在 STEP 成功后执行：
  1. `useCadStore.setState({ sourceCode:"", steps:[], parameters:[], activeStepIndex:0, lastError:null })`（清掉已失效的旧程序视图）；
  2. `await useCadStore.getState().connectBackend()`（重新探测 kernel）；
  3. `useCadStore.setState(s => ({ geometryRevision: s.geometryRevision + 1 }))` 触发交付面板重探。
  （这些是 store 的公共 `setState`/action，不需要改 `cadStore.ts`。）
- **i18n 合并**：`features/{capabilities,delivery,import,diagnostics}/messages.ts` 的 zh 表可直接并入 `i18n/zh-CN.ts`（key 前缀隔离，无冲突）；en 已是全量镜像类型，可直接搬。
- **六态**：所有跨 WP 状态显示用 `StatusPill`（`text` 必填）；词表以 `contracts.STATUS_KINDS` / `STATUS_LABEL_KEYS` 为唯一来源（本 WP 已按 Lead 通知改完，不再自建 `Record<StatusKind, …>` 文案映射）。

---

## 12. 审查建议关注点

1. `probe.ts` 的"冲突不乐观"分支（summary live × bundle unavailable → unknown）与"无 bytes 无原因 → unknown"是否满足审查者对 G-7 的口径。
2. `exportKind.ts` 用 MCP 工具而非 `POST /api/export/stp`：确保审查者认可"AP242 开关必须真实生效（HTTP 路由硬编码 true）"这一取舍。
3. `diagnosticsStore` 模块加载即订阅错误观察者：是否存在测试/多实例副作用（测试通过 `clearDiagnostics()` 隔离）。
4. feature-local i18n（不改 G0）与 Lead 合并顺序。
5. 全树 `tsc`/`vitest` 的 2 处并行失败是否为 G2/G4 合并阻塞项（非本 WP）。
