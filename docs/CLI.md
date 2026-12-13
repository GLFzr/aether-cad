# AETHER-CAD CLI —— `aether-app <command>`（AI 原生操作面）

> **文档基线**：`aether-app` **0.1.0** · 信封 `schema_version` = **`"1.0"`** · 命令 **24** 条（`help --json` 本机实测，2026-12-13，`cargo build -p aether-app` 的 debug 构建）。
> **唯一权威**：命令面来自 `crates/aether-app/src/cli/` 下各模块的 `COMMANDS` 常量（由 `cli::commands()` 汇总）；本文件的命令表由 `help --json` 的字段**逐字**生成，不是手抄的第二份清单。
> **机器判据**：`crates/aether-app/tests/wp_w10_cli_docs.rs`（`docs/CLI_PLAN.md` §6 的 **C8**）。命令名、`usage` 字符串、退出码表、`docs/cli_parity.json` 计数任何一处与代码/文件不一致，该测试即红灯。
> **诚实性铁律**：本文档只描述代码**实际做到**的事；未接线、未实现、被内核拒绝的能力在 §8/§9 逐条标注，不用「计划」冒充「已实现」。

---

## 1. 定位：一条接缝，两个入口

**一句话：** `aether-app <command>` 把**同一个函数** `LiveAppBackend::dispatch_http(method, path, body)`（`crates/aether-app/src/server.rs:30`）包装成确定性、可脚本化的进程命令——CLI 不是第二套模型、第二套 DSL 或第二个几何内核，它是同一内核、同一 JSON 的另一个调用面。

| 面 | 入口 | 用途 | 关系 |
| --- | --- | --- | --- |
| CLI | `aether-app <command>`（本文档） | AI/脚本/CI 的确定性操作面：一次调用一个动作，stdout 恰好一个 JSON | 进程内直接调 `dispatch_http`，**无端口、无网络栈**（D-CLI-2） |
| HTTP | `aether-app serve`（`POST /api/evaluate`、`/api/export/*`、`/api/mcp` …） | WebUI 与外部客户端 | 与 CLI **同一个** backend 构造函数与同一路由表 |
| WebUI | `apps/workbench-ui`（`serve` 起的内嵌 bundle） | 人类视图：树/面板/时间线/视口 | 不删、不降级为「唯一入口」；CLI 与它读同一份内核响应 |

由此得到三条硬约束（`docs/CLI_PLAN.md` D-CLI-1..4，代码里逐条落地）：

1. **单二进制**：子命令与旧 flag（`--serve/--ui/--open/--mcp-stdio/--build-*`）在同一个 exe 里；`main.rs` 只在 `argv[1]` **不以 `-` 开头**时才把它当子命令。
2. **`data` 不改写**：信封只在外面加 `ok/schema_version/command/status[/view]`，`data` 里是内核响应的原样 JSON。唯一的派生视图是 `steps`，并且它自己声明 `"view": "projection"`。
3. **进程内一个内核实例**：`CliContext` 懒建 backend，`help`/`version` 不付内核冷启动成本；**跨进程不共享状态**（没有 daemon、没有会话目录，见 §7/§9）。

---

## 2. 命令表（与 `help --json` 逐字一致）

读法：`phase` 是交付阶段（1 = W10.1 内核命令，2 = W10.2 交付链路，3 = W10.3 AI 工具面，4 = W10.4 选择态命令面，5 = W10.5 脚本/会话，**WP-19.1 的 `edit`/`ui` 复用 5 = 实时会话**）；`usage` 与 `flags` 是 `help --json` 的原字符串（表格里 `|` 写作 `\|`，仅为 Markdown 转义，字符本身不变）。

| 命令 | phase | summary | usage | flags |
| --- | --- | --- | --- | --- |
| `anchors` | 4 | Spatial-anchor channel: `anchors list` reads the host-registered anchors (MCP tool aether_get_spatial_anchors, an honest empty list when none exist), `anchors add` registers one through POST /api/anchors with explicit ids/picks, `anchors remove` deletes one through DELETE /api/anchors/<id>. The GUI brush is replaced by explicit parameters. | aether-app anchors list   \|   aether-app anchors add --id <anchor_id> --feature <feature_name> --faces <2,7> --normal <nx,ny,nz> [--edges <5>] [--stroke <x,y,z;x,y,z>] [--selector <text>] [--note <text>]   \|   aether-app anchors remove --id <anchor_id> | `--id, --feature, --faces, --edges, --stroke, --selector, --note, --normal, --json, --pretty, --compact` |
| `audit` | 4 | Evaluate the program, then run the geometry-health audit over the whole timeline (MCP tool aether_audit_geometry_health): issues with their step, watertight/non-manifold/sliver findings, fillet request-vs-measured checks, and the construction-tool steps that were deliberately not judged as parts. | aether-app audit (--source "<dsl>" \| --source - \| --file <path>) [--pretty\|--compact] | `--source, --file, --json, --pretty, --compact` |
| `capabilities` | 3 | List the MCP tool menu (name + description, and input_schema with --schema). Generated from aether_mcp::tools::list_mcp_tools(), so it cannot drift from the MCP `tools/list` answer. | aether-app capabilities [--schema] [--json] [--help] [--pretty\|--compact] | `--schema, --json, --pretty, --compact, --help` |
| `dfm` | 4 | Evaluate the program, then run the manufacturability audit (MCP tool aether_check_dfm_manufacturability) on the active step: process, per-violation rows, tolerance-band findings and an optional worst-case clearance request. | aether-app dfm (--source "<dsl>" \| --source - \| --file <path>) [--process Cnc3Axis\|InjectionMolding] [--pretty\|--compact] | `--source, --file, --process, --json, --pretty, --compact` |
| `edit` | 5 | Rewrite the AetherScript source losslessly (delete-feature / suppress / unsuppress / set-arg / set-param / reorder). Headless: print or --out the new source. With --live: the running session applies, re-evaluates and records it on the shared undo stack. | aether-app edit <op> [args] (--source "<dsl>" \| --source - \| --file <path>) [--out <path>] [--live] [--pretty\|--compact] | `--source, --file, --out, --live, --headless, --session, --pretty, --compact` |
| `eval` | 1 | Evaluate an AetherScript program and return the kernel response (snapshots, parameters, evaluation). The mesh is omitted unless --mesh: fetch it with `snapshot`. | aether-app eval (--source "<dsl>" \| --source - \| --file <path>) [--mesh] [--pretty\|--compact] | `--source, --file, --mesh, --no-mesh, --json, --pretty, --compact` |
| `export` | 2 | Evaluate an AetherScript program, then export the active solid through POST /api/export/<kind> and write the bytes atomically to --out (or to --stdout). Reports kind/path/bytes/sha256/part_name. | aether-app export <kind> (--source "<dsl>" \| --source - \| --file <path>) (--out <path> \| --stdout) [--part-name <n>] [--pretty\|--compact] | `--out, --stdout, --part-name, --source, --file, --json, --pretty, --compact` |
| `health` | 1 | Kernel self-check: GET /api/health, verbatim. | aether-app health [--json] [--pretty\|--compact] | `--json, --pretty, --compact` |
| `help` | 1 | Describe the CLI surface: human-readable text, or --json for the machine-readable command list. | aether-app help [<command>] [--json] [--pretty\|--compact] | `--json, --pretty, --compact` |
| `import` | 2 | Import a STEP/DXF/IGES file through POST /api/import/<fmt> and return the kernel response verbatim (activated, summary, volume, schema …). A refused payload exits 3 with the kernel's own reason. | aether-app import <fmt> <path> [--pretty\|--compact] | `--json, --pretty, --compact` |
| `interference` | 4 | Multi-body interference between the workspace's named `let` bodies (MCP tool aether_check_interference): every body is tessellated by its owning backend and aether_assembly::interference::interference_report's own fields are passed through unchanged (pairs, interference_volume_mm3, min_distance_mm, min_distance_pair, triangle_pairs, distance_accuracy). --parts a,b narrows the check to a named subset. An empty pairs list is a clearance verdict only when report.distance_accuracy is exact_triangle_mesh; a body the backend cannot mesh degrades the report (distance_accuracy partial_bbox_fallback plus a `degraded` flag) and --pretty then says so in cli_interpretation. | aether-app interference [--parts <a,b>] [--source "<dsl>" \| --source - \| --file <path>] [--pretty\|--compact] | `--parts, --source, --file, --json, --pretty, --compact` |
| `mass` | 4 | Evaluate the program, then report mass properties of the active solid (MCP tool aether_mass_properties): volume mm3, centroid mm, density kg/m3 with its source, mass kg, and the world-origin inertia tensor where the backend integrates it. --density overrides the workspace material for this report. | aether-app mass (--source "<dsl>" \| --source - \| --file <path>) [--density <kg/m3>] [--pretty\|--compact] | `--source, --file, --density, --json, --pretty, --compact` |
| `mcp-call` | 3 | Call one MCP tool through POST /api/mcp with a JSON-RPC tools/call frame; data is the JSON-RPC `result` verbatim. A JSON-RPC error or an isError result is exit 3 with the kernel's own sentence in error.reason; malformed arguments are exit 2. | aether-app mcp-call <tool> [json-args] [--args-file <path>] [--help] [--pretty\|--compact] | `--args-file, --json, --pretty, --compact, --help` |
| `mcp-stdio` | 3 | Run the MCP stdio transport (aliases the legacy --mcp-stdio flag): AetherMcpServer::new().run_stdio_loop(), blocking until stdin reaches EOF. | aether-app mcp-stdio [--help] | `--help, --pretty, --compact` |
| `measure` | 4 | Distance between two explicit points, or between two faces (MCP tool aether_measure_spatial_distance: `point_a`/`point_b`, or `face_a`/`face_b` measured on the handle's exact B-Rep by the owning backend's `min_distance_subshapes`). The GUI selects geometry with the mouse; the CLI takes explicit points or face ids, so the same measurement needs no viewport. A curved face forces an upper bound, which the payload states as `exact: false` plus `error_bound_mm`. | aether-app measure --from <x,y,z> --to <x,y,z>   \|   aether-app measure --faces <a,b>   [--pretty\|--compact] | `--from, --to, --faces, --json, --pretty, --compact` |
| `params` | 4 | Evaluate the program, then list the parsed `@param` declarations with their current values, ranges and units (MCP tool aether_inspect_ast_and_params), plus the tolerance model, the inspection plan and the PMI subset — the CLI twin of the GUI parameter/tolerance inspector. | aether-app params (--source "<dsl>" \| --source - \| --file <path>) [--pretty\|--compact] | `--source, --file, --json, --pretty, --compact` |
| `rollback` | 4 | Truncate the constructive timeline to step N and make that step's solid the workspace result (MCP tool aether_rollback_to_feature): the source is cut at the statement that carries step N, re-evaluated, and data reports rolled_back, source_truncated_to_bytes, source_span_end_byte, semicolon_synthesized, step_count and volume_after_mm3 verbatim. Rolling back to the last step is a legal no-op (rolled_back:false, exit 0); an out-of-range step is refused with the valid range. Without --source/--file the process workspace is rolled back (meaningful inside `script`). | aether-app rollback <step> [--source "<dsl>" \| --source - \| --file <path>] [--pretty\|--compact] | `--step, --source, --file, --json, --pretty, --compact` |
| `scan` | 4 | Design-table / parameter-range sweep over the program (POST /api/scan = MCP tool aether_parameter_sweep): per-configuration volume, area, centroid, bbox, mass; one bad row carries its own error and the batch still completes. A sweep with neither --table nor --ranges is refused by the kernel with its own sentence. | aether-app scan (--source "<dsl>" \| --source - \| --file <path>) (--table <json\|@file> \| --ranges <json\|@file>) [--pretty\|--compact] | `--source, --file, --table, --ranges, --json, --pretty, --compact` |
| `script` | 5 | Run several CLI commands in one process against one kernel workspace (so one command's state is visible to the next), in file order. Stops at the first non-zero exit unless --keep-going; the process exit code is the first failing command's code and data.results holds one standard envelope per command. | aether-app script <file.json> [--keep-going] [--json\|--pretty\|--compact] | `--keep-going, --json, --pretty, --compact` |
| `serve` | 2 | Run the blocking HTTP kernel server plus the embedded Workbench UI on 127.0.0.1:<port> (default 7878). The legacy `--serve <port> [--ui] [--open]` form keeps working. | aether-app serve [--port <n>] [--ui] [--open] | `--port, --ui, --open` |
| `snapshot` | 1 | Write the binary mesh of one evaluated step to --out (or to --stdout) and report step/bytes/sha256/out. --source/--file evaluates the program first (Phase 1 has one backend per process). | aether-app snapshot <n> --out <path> [--source "<dsl>" \| --file <path>] [--pretty\|--compact] | `--out, --stdout, --source, --file, --json, --pretty, --compact` |
| `steps` | 1 | Evaluate, then project the constructive timeline: step_count, per-step feature/op_kind/volumes/watertight/warning/mass_kg, and the parameters. | aether-app steps (--source "<dsl>" \| --source - \| --file <path>) [--mesh] [--pretty\|--compact] | `--source, --file, --mesh, --no-mesh, --json, --pretty, --compact` |
| `ui` | 5 | Drive/read the running workbench: state, camera, style, section, stage, panel, tab, select, exec, undo, redo, screenshot. Requires a live session (--session <pid> to pick one). | aether-app ui <subcommand> [args] [--session <pid>] [--pretty\|--compact] | `--session, --live, --headless, --out, --view, --position, --target, --axis, --offset, --pretty, --compact` |
| `version` | 1 | Report the binary version and the JSON envelope schema version (AI discovery). | aether-app version [--json] [--pretty\|--compact] | `--json, --pretty, --compact` |

补充说明（不属于 `help --json` 的字段，但影响正确使用）：

- `--json` 是**默认行为**（每命令都输出信封），保留该 flag 只为与计划文档的拼写一致；不带它也一样输出 JSON。
- `--pretty` 给人、`--compact` 给机器；两个都给时 **compact 胜**（`Invocation::from_tokens` 的决定）。
- `snapshot`/`export` 的 `--stdout` 与 `--out` 互斥；`export` 必须二选一，`snapshot` 必须二选一。
- `anchors`、`measure` 的 `usage` 里有多段式拼写，段与段之间用 `|` 分隔，各自是独立可用的调用形态。

---

## 3. JSON 契约

### 3.1 成功信封

字段顺序固定（`SuccessEnvelope` 结构体序列化，不是 `json!` 的键排序）：`ok` → `schema_version` → `command` → `status` → [`view`] → `data`。`view` 只在派生视图出现（当前仅 `steps` 的 `"projection"`）。

`aether-app health`（实测，exit 0）：

```json
{"ok":true,"schema_version":"1.0","command":"health","status":200,"data":{"kernel":"AETHER-KERNEL-L6","status":"ok"}}
```

`aether-app steps --source '<box |> drill_hole>'`（实测，exit 0；`data` 是内核 `snapshots[]` 的**投影**，所以带 `view`）：

```json
{"ok":true,"schema_version":"1.0","command":"steps","status":200,"view":"projection","data":{"parameters":[],"step_count":2,"steps":[{"feature":"base","index":0,"mass_kg":0.031400000000000004,"op_kind":"Extrude","volume_after_mm3":4000.0,"volume_delta_mm3":4000.0,"warning":null,"watertight":true},{"feature":"drill_hole","index":1,"mass_kg":0.02985865610433251,"op_kind":"BooleanSubtract","volume_after_mm3":3803.6504591506377,"volume_delta_mm3":-196.34954084936223,"warning":null,"watertight":true}]}}
```

`aether-app export stp --source … --out part.stp`（实测，exit 0；`data` 是 CLI 自己的交付回执，`part_name` 为 `null` 表示**调用方没给** `--part-name`，内核用它自己的默认名）：

```json
{"ok":true,"schema_version":"1.0","command":"export","status":200,"data":{"bytes":15691,"content_type":"text/plain","kind":"stp","part_name":null,"path":".tmp-w10/rundir/p.stp","sha256":"62d23ed8df16861632cbf34e07556c284e55ccfd48d200d54bd1fe02ab8e86aa"}}
```

投影/回执字段的诚实规则（`cli/kernel.rs`、`cli/delivery.rs`）：

- 内核没报的字段一律 JSON `null`（例如 `mass_kg` 在无材料时、`warning` 在无自愈时），**不编造默认值**——默认值和实测值必须可区分；
- `steps` 若拿到的 200 响应里**没有** `snapshots` 数组，不作「0 步」处理，而是 `kind:"kernel"` 失败（退出码 4）；
- `export` 拿到 2xx 但 0 字节时同样判 `kernel` 失败，绝不把「零字节交付物」报成成功。

### 3.2 失败信封

字段顺序：`ok` → `schema_version` → `command` → `status` → `error{kind,reason[,detail]}` → [`data`]。`error.reason` 是**内核原句逐字透传**（先取 `error`，再 `reason`，最后原文 body），CLI 不改写、不摘要。

内核拒绝（实测，exit 3；`detail` 里带上「上次程序的时间线已被清空」这一事实）：

```json
{"ok":false,"schema_version":"1.0","command":"eval","status":422,"error":{"kind":"refused","reason":"Evaluation failed: Syntax error at 1:9: Expected identifier, found '' (snippet: 'let a = ', suggestion: Provide a valid identifier name.)","detail":"stale_state_cleared=true"},"data":{"error":"Evaluation failed: Syntax error at 1:9: Expected identifier, found '' (snippet: 'let a = ', suggestion: Provide a valid identifier name.)","evaluation":{"error":{"code":-32000,"message":"Syntax error at 1:9: Expected identifier, found '' (snippet: 'let a = ', suggestion: Provide a valid identifier name.)"},"id":1,"jsonrpc":"2.0"},"stale_state_cleared":true}}
```

用法错误（实测，exit 2；缺位置参数时 `reason` 直接列出可接受的值）：

```json
{"ok":false,"schema_version":"1.0","command":"import","status":400,"error":{"kind":"usage","reason":"import needs a format and a path: `aether-app import <fmt> <path>`; formats: stp, step, dxf, iges, igs"}}
```

内核通道不可用（实测，exit 4；保留内核真实 `status: 501` 而不是抹平成 500）：

```json
{"ok":false,"schema_version":"1.0","command":"export","status":501,"error":{"kind":"kernel","reason":"the active solid carries no sheet-metal thickness / bend attributes, so a true flat pattern cannot be derived"},"data":{"error":"the active solid carries no sheet-metal thickness / bend attributes, so a true flat pattern cannot be derived","export":"dxf"}}
```

IO 失败（实测，exit 5；`--out` 的父目录不存在，`write_atomic` 不造目录、不落半截文件）：

```json
{"ok":false,"schema_version":"1.0","command":"export","status":500,"error":{"kind":"io","reason":"cannot write the stp export to `.tmp-w10/rundir/missing/p.stp`: 系统找不到指定的路径。 (os error 3)"}}
```

### 3.3 `schema_version` 语义

- 常量在 `crates/aether-app/src/cli/mod.rs:45`（`SCHEMA_VERSION = "1.0"`），出现在**每一个**信封（成功与失败都有），也出现在 `version` 与 `help --json` 的 `data` 里；
- **加字段不升版本**；**删字段或改语义必须升 major**（§5.4 的冻结承诺）；
- AI 侧的正确用法：`version` 取 `schema_version` 与二进制版本，把两者都记进调用日志；不要把二进制版本当契约版本。

---

## 4. 退出码（稳定 API，不许改语义）

五档，唯一实现点是 `OutKind::exit_code()`（`crates/aether-app/src/cli/mod.rs:240`）；信封里的 `error.kind` 字符串与之一一对应。

| 退出码 | `error.kind` | 含义 | 触发条件 |
| --- | --- | --- | --- |
| `0` | `ok` | 成功 | 内核 2xx 且信封 `ok:true`（`snapshot`/`export` 的 `--stdout` 二进制通道同样以 0 结束） |
| `2` | `usage` | 用法错误 | 未知命令、缺位置参数、互斥参数（`--file`+`--source`、`--out`+`--stdout`、`--table`+`--ranges`、`--faces`+`--from/--to`）、`--file`/`--args-file` 读不到、`json-args` 不是 JSON 对象、未知 export kind / import fmt、`snapshot` 缺 `--out`/`--stdout` |
| `3` | `refused` | 内核拒绝 | HTTP 4xx（400/404/409/422…）、JSON-RPC `error`、产品命令收到工具 `supported:false`、以及 `measure --faces <非法面 id>` / `rollback <越界步>` 的**显式**拒绝 |
| `4` | `kernel` | 内核故障 | HTTP 5xx（含 501 通道不可用、502 导出工具失败）、panic 兜底、响应不是 JSON、`export` 返回 0 字节、信封无法编码 |
| `5` | `io` | IO 错误 | 读 stdin 失败、写 `--out`/临时文件/rename 失败、`serve` 监听失败、`mcp-stdio` 循环以 IO 错误结束 |

两条容易踩的语义（都是实测出来的，不是推测）：

1. **退出码看 `error.kind`，不看 `status`。** `measure --faces <非法面 id>` 是 JSON-RPC `error` + `kind:"refused"`（`status` 422）→ **exit 3**（请求被理解、答案是「这一对面不存在」）；`export dxf` 是 `status:501` + `kind:"kernel"` → **exit 4**（通道不可用）。两种含义都靠 `kind` 区分，不要用 `status` 猜。
2. **JSON-RPC 层的拒绝走 HTTP 200。** `mcp-call` 拿到 `error` 对象时信封是 `ok:false, status:200, error.kind:"refused"`，进程退出码 3。别用 `status` 判成败，用 `ok`/退出码。

实测对照（本机 debug 构建，`exit=` 为真实进程码）：

| 命令 | 退出码 |
| --- | --- |
| `aether-app health` | **0** |
| `aether-app eval --source 'let a = '` | **3**（422 + refused） |
| `aether-app import step bad.stp` | **3**（422 + refused，坏 STEP） |
| `aether-app rollback 99 --source '<box>'` | **3**（越界：3 步时间线上没有第 99 步） |
| `aether-app script missing.json` | **2**（脚本文件读不到 + usage） |
| 拼错的命令字（例如把 `eval` 写成 `evl`） | **2**（unknown command + usage） |
| `aether-app snapshot 0 --source '<box>'`（缺 `--out`/`--stdout`） | **2**（usage） |
| `aether-app export dxf --source '<box>' --out p.dxf` | **4**（501 + kernel） |
| `aether-app export stp --source '<box>' --out missing/p.stp` | **5**（写文件失败 + io） |

---

## 5. 输出纪律（AI 与管道的地基）

1. **stdout 恰好一个 JSON 文档**（默认 compact，**无**尾换行；`--pretty` 是缩进 JSON + 恰好一个尾换行）。绝不复用 stdout 打日志、进度、警告。
2. **二进制只走 `--out` 或显式 `--stdout`**：`snapshot --stdout`、`export … --stdout` 时 stdout **只有**产物字节，**没有**信封（`data` 仍在进程内构造，只是不打印）。JSON 与二进制永不同流。
3. **日志/告警/人类提示一律走 stderr**（`serve` 的启动说明、`--ui`/`--open`/端口不为 7878 的提示都在 stderr）。
4. **默认 compact**（Q3a 决策）：省 token、AI 友好；`--pretty` 给人读。
5. **`--out` 是原子写**：`write_atomic` 先写同目录的 `.tmp-<pid>-<seq>-<name>`，`flush`+`sync_all` 后一次 `rename` 覆盖目标。任何一步失败都删掉临时文件并返回 IO 错误（exit 5）——**非零退出码恒等于「目标文件没有被替换」**。父目录不自动创建：路径写错就报错，不悄悄造目录。
6. **确定性**：同一输入重复执行，除耗时字段外逐字节相同；`export` 的字节由内核保证（`AETHER_STEP_TIMESTAMP` 可钉住 STEP 里的时间戳）。
7. **三个 stdout 例外，必须知道**：
   - `help`（不带 `--json`）与 `<command> --help` 输出**人类文本**（不是 JSON）；
   - `mcp-stdio` 的 stdout 是 **JSON-RPC 流**，循环结束时**零字节**（绝不追加信封）；
   - `serve` 的 stdout 有**一行 legacy 启动播报**（`server.rs:546` 的 `println!`），见 §10。

---

## 6. AI 操作契约（`docs/CLI_PLAN.md` §7.1）与推荐调用序列

### 6.1 五条契约

1. **一次调用一个动作**：不需要维护坐标、像素、DOM、相机或选择态；测量点给坐标，锚点给面/边 id。
2. **自描述**：`help --json`（命令面）、`capabilities [--schema]`（30 个 MCP 工具，与 MCP `tools/list` 同源）、`version`（版本 + schema）足以让调用方在无文档情况下发现全部能力。
3. **失败可自动修正**：`error.reason` + `status` + 退出码三元组足以决定下一步——改参数（3）、改命令拼写（2）、换目标路径（5）、或报告内核缺陷（4）。
4. **幂等**：`eval` 重复执行结果一致；`export --out` 原子替换，失败不留残留文件。
5. **状态显式**：没有隐式全局状态，只有两种**显式**作用域——① 一条命令一个进程（D-CLI-4 第 1 档）：进程结束即弃，**跨进程状态不保持**（本机实测：`anchors add` 在 A 进程写入后，B 进程 `anchors list` 读到 `anchor_count: 0`）；② `script <file.json>`（D-CLI-4 第 2 档）：一个进程里按文件顺序跑多条命令，共享**同一个**内核工作区（同文件内 `anchors add` → `anchors list` 读到 `anchor_count: 1`，实测见 §7.2）。默认没有常驻 daemon、也没有 `--session-dir`（§9）；**WP-19.1 新增第三种显式作用域**：`--live`（或 `AETHER_LIVE=1`）把一个**本来就存在**的 GUI 会话当作工作区，见 §6.3。`--headless` 强制回到前两档。

### 6.2 推荐调用序列（发现 → 建模 → 检查 → 导出 → 回读）

```bash
# 0) 发现
aether-app help --json                       # 24 条命令 + usage + flags + phase
aether-app capabilities                      # 30 个 MCP 工具名 + 描述（--schema 带 inputSchema）
aether-app version                           # 二进制版本 + schema_version

# 1) 建模（一次求值 = 一条完整程序；失败拿内核原句）
aether-app eval --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm) |> drill_hole(center = [10.0mm, 10.0mm, 0.0mm], diameter = 5.0mm, depth = 10.0mm);'

# 2) 检查（同一条源，逐项读数）
aether-app steps  --source '<同一段源>'       # 时间线：每步体积/水密/告警/质量
aether-app mass   --source '<同一段源>' --density 2700
aether-app audit  --source '<同一段源>'       # 几何健康审计
aether-app dfm    --source '<同一段源>' --process Cnc3Axis
aether-app params --source '<同一段源>'       # @param + 公差模型 + PMI 子集
aether-app scan   --source '<同一段源>' --ranges '{"L": {"min": 100, "max": 140, "steps": 3}}'

# 3) 导出（原子写 + sha256 回执）
aether-app export stp --source '<同一段源>' --out build/part.stp --part-name Bracket
aether-app export stl --source '<同一段源>' --out build/part.stl
aether-app snapshot 1 --source '<同一段源>' --out build/step1.mesh   # 该步的二进制网格

# 4) 回读（几何一致性的闭环）
aether-app import step build/part.stp        # activated/summary/volume/representation 原样返回
```

要点：

- 每个命令都要**自带源**（`--source`/`--file`/`--source -`）——`export`/`snapshot`/`steps`/`mass`/`dfm`/`audit`/`params`/`scan`/`rollback`/`interference` 都是「一次性」命令（D-CLI-4 第 1 档）；不传源时内核的「还没求值」409/404 会原样透传。
- `eval` 默认**不带** mesh（`--mesh` 才带）；网格走 `snapshot` 的二进制通道，避免几十 MB JSON 撑爆管道（§10 R3）。
- 失败重试的正确读法：`error.kind:"refused"` → 改参数/改源；`"usage"` → 改命令行；`"io"` → 改路径/权限；`"kernel"` → 报告缺陷或换通道。
- 选择态命令的等价表达：GUI 的鼠标选择在 CLI 变成显式参数（`--faces 2,7`、`--edges 5`、`--from/--to`、`--id`），四条 `context.*` 因此被判 `not_applicable` 并各自带理由（§8.1）。

---

### 6.3 `--live`：把**正在运行的** GUI 会话当工作区（WP-19.1）

默认模式一个字没变：一条命令一个进程、`dispatch_http` 进程内求值、绝不误连人桌面上开着的窗口（C1–C8 与 CI 依赖这一点）。`--live` 是**显式选择**的另一条作用域：

| 形态 | 行为 |
| --- | --- |
| `aether-app <cmd>` | 进程内隔离求值（默认，D-CLI-2 不变） |
| `aether-app --live <cmd>` | 通过 HTTP + 每会话随机 `X-Aether-Token` 发给活着的 SessionHub，改动实时广播给 GUI |
| `aether-app --headless <cmd>` | 强制第一档（覆盖 `AETHER_LIVE=1`，用于脚本里"我就是要离线跑一次"） |
| `AETHER_LIVE=1 aether-app <cmd>` | 同 `--live`，给 GUI 内置终端和 CI 脚本用 |
| `aether-app --session <pid> <cmd>` | 同时开了多个工作台时点名一个；pid 与记录不符会按名字拒绝 |

会话发现：`~/.aether/sessions/active.json`（`AETHER_SESSION_FILE` 可整体改写路径），内容 `{pid, port, token, started_at}`，由服务端在**绑定之后**写入，退出时删除；记录指向一个不监听的口会被判为 stale、删掉并明确报错，不会让调用方干等。

`--live` 下走 HTTP 的一级命令：`eval`、`edit`、`rollback`、`export`、`health`（其余命令保持进程内行为——转发它们只会加延迟，不会让会话多知道任何事）。`aether ui <subcmd>` 则**总是**要活会话：它驱动的是窗口，没有窗口就明确 503。

```bash
# 人在 GUI 里点了一个圆角面，AI 在终端先读状态，再改，再撤销
aether-app ui state                                   # 读 camera/stage/selected_tnp_ids/sketch_dof
aether-app --live edit delete-feature 1               # 改源码 → 会话重求值 → SSE doc_updated
aether-app --live ui undo                             # 同一个 Rust 事务栈，Ctrl+Z 等价
aether-app --live ui camera --view iso                # 向 GUI 发 ui_command，等真实 ack（超时 5 s 报 504）
```

---

## 7. `script`：一个进程里跑多条命令（共享工作区）

`script <file.json>` 把一串 CLI 命令放进文件，在**一个进程**里按顺序执行，因此它们共用**同一个** `CliContext`／内核工作区（`docs/CLI_PLAN.md` D-CLI-4 第 2 档）。

它存在的唯一理由就是共享状态：`anchors add` 之后同文件里的 `anchors list` 能看到刚写入的锚点，而两个独立进程做不到（§6.1 第 5 条）。它不是 daemon：进程结束，工作区就没了。

### 7.1 文件形态（三种都接受）

推荐形态（对象 + `commands`，报错时能指认文件）：

```json
{"commands": [
  ["anchors", "add", "--id", "@A1", "--feature", "base", "--faces", "2,7", "--normal", "0,0,1"],
  ["anchors", "list"]
]}
```

裸数组：

```json
[["eval", "--source", "let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);"]]
```

对象项（可与上面两种**混用**）：

```json
[{"command": "rollback", "args": [0, "--source", "let base = box(dx = 20.0mm);"]}]
```

规则（每一条都对应一个真实的解析分支）：

- 每个元素是**一个 argv**：首 token 是命令字（`anchors`／`eval`／…），其余是它的参数与 flag——与命令行逐 token 对应（`--flag value` 就是两个 token）。
- 对象项只有两个真实字段：`command`（字符串，必填）与 `args`（数组，可省略或为 `null`）。**没有** `flags: {...}`——flag 一律写进 `args`。
- JSON 标量可当 token（`["snapshot", 0, "--out", "m.bin"]` 里的 `0` → `"0"`）；把数组/对象当 token 是 usage 错误（`--flag=[…]` 属于 `--source`/`--table` 的 JSON 内容，不是命令行）。
- 首 token 不允许是 `script` 自己（见 7.3）。
- 一个文件里写几条就按几条执行；`{"commands": []}` 是**真跑了零条**（exit 0、`executed:0`），不是失败。

### 7.2 输出：一个信封 + 一份报告

stdout 仍然**恰好一个** JSON 信封（§5），`data` 是脚本报告（实测，`results` 内容为阅读而省略）：

```json
{"ok":true,"schema_version":"1.0","command":"script","status":200,"data":{"script":"shared.json","executed":3,"failed_at":null,"stopped_early":false,"results":[ …每条命令的完整标准信封… ]}}
```

| 字段 | 含义 |
| --- | --- |
| `data.script` | 脚本的**文件名**（路径最后一段；没有文件名的路径原样给出） |
| `executed` | 实际**尝试执行**的条数 |
| `failed_at` | 首个失败命令的下标；全成功为 `null` |
| `stopped_early` | **只有当失败确实留下未执行命令**时才为 `true`（最后一条失败 → `false`；`--keep-going` 恒为 `false`） |
| `results[]` | 每条命令的**标准信封**（`{ok, schema_version, command, status, [view,] data/error}`），与单独执行那条命令的 `aether-app <cmd>` 输出**深度相等**（同一个 `outcome_envelope` 构造）——报告不是第二套形状 |

实测（`shared.json`：`anchors add` → `anchors list` → `eval`）：`executed:3`、`failed_at:null`、`stopped_early:false`，且 `results[1].data.anchor_count` 为 `1` —— 第二条命令真的看到了第一条写入的锚点。

### 7.3 失败语义与退出码

- **失败即停**（默认）：首个非零退出的命令之后不再执行；`--keep-going` 跑完全部，但**仍只报首个**失败。
- 有失败时外层信封是 **`ok:false`**：`error.kind`／`status` 取**首个失败命令自己的**，`error.reason` 里逐字嵌入该命令的原句（`script command #N (`cmd`) exited with code C; its own sentence follows verbatim: …`），`data` 仍是完整报告。**绝不出现 `ok:true` 配非 0 退出码**。
- **进程退出码 = 首个失败命令的退出码**（0/2/3/4/5，§4）：脚本只转发、不重新分类——内核拒绝仍是 3，用法错误仍是 2。
- 实测失败例（`[["eval","--source","let a = "],["health"]]`）→ exit **3**、`status:422`、`kind:"refused"`、`failed_at:0`、`executed:1`、`stopped_early:true`，`reason` 里嵌着 `eval` 自己的语法错误原句。加 `--keep-going` 则 `executed:2`、`stopped_early:false`，退出码仍是 3（首个失败）。
- 逐条边界（都判**该条** usage = exit 2，再按上面的失败规则处理外层）：
  - **嵌套 `script`**（`["script", "x.json"]`）：`reason` 说明「脚本不能调用自己（无递归），把嵌套命令平铺进同一个文件」；`dispatch` 不会被重入，自引用文件不会挂死。
  - **会写裸字节到 stdout 的命令**（`snapshot --stdout`、不带 `--json` 的 `help`）：报告里没有裸字节字段，所以判该条 usage，`reason` 提示改用 `snapshot … --out <path>` 或 `help --json`——不静默丢弃、不 base64 塞进非契约字段。
  - **文件读不到 / 不是 JSON / 形态不认识**：整个 `script` 直接 exit 2，`reason` 会贴出三种可接受形态与「找到的是什么」。
- 与 §5 的关系：脚本的 stdout 永远只有一个 JSON（它的命令不能是 `snapshot --stdout` 这类裸通道），所以 `script` 可以安全地嵌进管道与 AI 调用循环。

---

## 8. 能力边界（诚实）

### 8.1 `docs/cli_parity.json`：90 条 vs 计划里的 76/80

`docs/cli_parity.json` 的 `summary` 为 `covered = 17`、`not_applicable = 37`、`deferred = 36`（合计 **90** = `ui_static_commands` 86 + `context_commands` 4）。`docs/CLI_PLAN.md` §4.5/§9/§13 写的是「76 条静态命令」（+4 条 `context.*` = 80）——**差异不是抽取错误**，是 UI 目录自己长大了（`view.filter.*`、`view.units.*`、`model.rib` 等后加命令让静态命令从 76 变成 86）。矩阵以 `apps/workbench-ui/src/commands/catalog.ts` 为准。

计数规则（`cli_parity.json` 的 `counting_rule` 原文要点）：按 `id: "…"` 从 `catalog.ts` 抽取并去重得 90 条 —— 79 条字面出现在 8 个 `const *_COMMANDS` 数组内；7 条由 `...STANDARD_VIEWS.map((entry) => viewportCommand({ id: entry.id }))` 展开（这 7 条的 id 字面也在文件里，不重复计数）；4 条是 `getContextCommands()` 依选中态生成的 `context.*`。C4 的断言口径因此是 `entries.len() == ui_static_commands + context_commands`，而不是计划文本里的 80。

- **covered 17**：`file.open`→`eval --file`、`model.rebuild`→`eval --source`、`inspect.tree`/`inspect.watertight`→`steps`、`inspect.parameters`/`inspect.tolerance`→`params`、`inspect.massProperties`→`mass`、`inspect.dfm`→`dfm`、`inspect.measure`→`measure --from/--to`（WP-18.2 起也支持 `measure --faces <a>,<b>` 的面-面最小距离）、`inspect.designTable`→`scan --table`、`help.palette`→`help --json`、`help.about`→`version`、**`edit.rollback`→`rollback <step>`**、**`inspect.interference`→`interference [--parts a,b]`**（后两条由 K1 的内核产品通道补齐）、**`edit.deleteFeature`→`edit delete-feature <step>`**、**`edit.undo`→`ui undo`**、**`edit.redo`→`ui redo`**（后三条由 WP-19.1 的 SessionHub 补齐：headless 侧直接调用 WP-20.3 的 `BidirectionalAstRewriter`，`--live` 侧由运行中的会话应用/重求值/压栈；`ui undo`/`ui redo` 撤销的是**会话文档**，无活会话时给明确 503，不假装成功）。
- **not_applicable 37**：GUI 专有的视口/相机/显示态/面板停靠/键位/首选项（`view.*` 22、`panel.*` 4、`context.*` 4、`file.saveCopy`、`help.shortcuts`、`settings.preferences`、`model.boolean`/`model.pattern`（纯 chooser）、`model.mate`/`model.insertComponent`（内核显式拒绝装配 DSL））。每条都带理由：CLI 没有视口/指针，等价物是显式 id 参数或内核读数。`view.*`/`panel.*` 的 22+4 条另加了一句口径说明：`aether ui camera/style/panel/...` 驱动的是**GUI 的**视口，不是 CLI 自己的，所以在 WP-19.2 前端桥落地前它们仍不是 `covered`。
- **deferred 36**：分了四类，其中**仍有内核缺口**的见 §8.2。

### 8.2 `deferred` 里的内核缺口（逐条）

| 缺口 | CLI 侧现状（实测） | 缺的是什么 |
| --- | --- | --- |
| `edit.rollback` | `rollback <step>` | **已具备**（K1 产品通道）：`aether_rollback_to_feature` 按该步 `source_span.end_byte` 截断源码（补 `;` 并报告 `semicolon_synthesized`）、重求值，并把 `last_final_handle` 换成该步实体。实测 `box(20,20,10) |> fillet` 回滚到 0 后 `volume_after_mm3 = 4000.0`（回滚前 3839.032…）；回滚到末步是合法无操作（`rolled_back:false`，退出码 0）；越界给范围。 |
| `inspect.interference` | `interference [--parts a,b]` | **已具备**（K1 产品通道）：新工具 `aether_check_interference` 把每个具名 `let` 实体交给 `aether_assembly::interference::interference_report`，报告字段原样透传。实测两体重叠 10 mm → `pairs` 非空、`interference_volume_mm3 = 4000.0`；相距 100 mm → `pairs` 空且 `min_distance_mm = 80.0`、`distance_accuracy = exact_triangle_mesh`；单实体 → 显式拒绝（不返回空 `pairs`）。 |
| `model.*`（23 条：`boolean.union\|subtract\|intersect`、`pattern.linear\|circular`、`hole`、`counterbore`、`shell`、`fillet`、`chamfer`、`mirror`、`nurbs`、`gear`、`thread`、`helix`、`box`、`cylinder`、`sphere`、`extrude`、`revolve`、`sweep`、`loft`、`rib`） | 无对应子命令；等价路径是**手写 DSL 算子**后 `eval --source` | **缺 `template`/`apply` 这类「插入算子模板」子命令**。命名参数必须写全：`box(1, 2, 3)` 会解析，但 `dx/dy/dz` 会静默回落到 100/80/50 mm 默认值 |
| `edit.deleteFeature` | `edit delete-feature <step>` | **已具备**（WP-19.1）：headless 调 WP-20.3 的 `delete_feature_step`（字节级 splice、返回前自解析），`--live` 由会话应用+重求值+压栈。实测 `box|>drill_hole` 删第 1 步后源码逐字节等于只留 base 的语句、`step_count` 2→1；有下游依赖时列名拒绝（409） |
| `inspect.material` | `mass --density <kg/m³>` 只按该密度**报告**，**不改**工作区材质 | **缺「设材质」入口**：把 `density_kg_m3` 挂到工作区目前只有 MCP `aether_apply_code_patch` 的参数能做（`mcp-call` 可调，但不是一等命令） |
| `view.section.toggle\|flip\|on\|off` | `ui section --axis <x\|y\|z> --offset <mm> [--disable]` | 截交数据在内核里有（MCP `aether_render_section_cut` 给 Z 平面轮廓 + 面积/周长），但 CLI 没把它提升成命令；临时替代是 `mcp-call aether_render_section_cut '{}'` |
| `deliver.export.stp\|stl\|igs`、`deliver.export.panel`、`deliver.drawing`、`deliver.import`、`deliver.diagnostics`、`deliver.capabilities` | `export`/`import`/`capabilities` **都已实装**（§2 命令表里可见，本文件给出实测回执） | parity 里仍记 `deferred` 的原因是**跨代理验收口径**：这些由 W10.2/W10.3 交付并各自验收，parity 矩阵（W10.4）不重复判 `covered`。真正的产品缺口只有 `deliver.diagnostics`（没有把 health/选体量/水密/告警组装成一份面板摘要的命令）与 `deliver.export.panel`（要逐个 kind 调用） |

### 8.3 `dxf` 通道：内核恒不可用

`export dxf` 走 `POST /api/export/dxf` → 内核的 `sheetmetal_dxf`（钣金展开图）通道。实体没有钣金厚度/折弯属性时该通道**恒为空**，`server.rs` 于是把 `unavailable[channel]` 的内核原句变成 **HTTP 501**，CLI 按 5xx 规则报 `kind:"kernel"`、退出码 **4**，并且**不落文件**。

实测（`box` 源）：`export dxf` → exit 4、`status:501`、`reason:"the active solid carries no sheet-metal thickness / bend attributes, so a true flat pattern cannot be derived"`，`--out` 目标不存在。

也就是说：**`dxf` 是当前 10 个 export kind 里唯一一个「任何实体都拿不到字节」的通道**（UI 侧的钣金面板同样不可用）。其余 9 个 kind 在本机实测的结果见 §8.4。

### 8.4 export/import 通道实测（`box 20×20×10` 源，本机）

| kind | 结果 |
| --- | --- |
| `stp` / `step` | 200，15691 B |
| `igs` / `iges` | 200，2349 B |
| `hlr_dxf` | 200，5397 B |
| `hlr_svg` | 200，4767 B |
| `stl` | 200，2498 B |
| `dxf` | **501 → exit 4**（§8.3） |
| `drawing_dxf` / `drawing_svg` | 200，**但需要尺寸来源**：无 `@param` 长度且无平面草图距离约束时 409 → exit 3，原句「…a drawing would have to invent its dimensions; declare the dimension source first」 |

导入侧：`import step <自己的导出>` → 200，`activated:true`、`representation:"MANIFOLD_SOLID_BREP"`、`schema:"AP242"`、`is_watertight:true`；坏 STEP → 422 → exit 3（内核原句「…carries no readable FILE_SCHEMA declaration…」）；路径不存在也是 422 → exit 3，**由内核**给出，CLI 不预检（预检会把精确诊断换成猜测）。

### 8.5 `supported:false` 的判读规则（两个模块同一口径）

- **产品命令**（`mass`/`dfm`/`audit`/`params`/`measure`/`anchors list`）走 `cli/selection.rs`：工具返回 `supported:false` 时转成 `kind:"refused"`、**退出码 3**，保留内核原句。
- **`mcp-call`** 走 `cli/ai.rs`：同样把 `result.supported:false` 判为 `kind:"refused"`、**退出码 3**（判据 `crates/aether-app/tests/wp_w10_cli_contract.rs::an_unsupported_kernel_answer_is_refused_by_both_modules`）。理由：能力不可用却返回 `ok:true` 正是 CLI 契约禁止的「返回成功但什么也没做」，而且它会与产品命令自相矛盾。
- `data` 仍原样保留内核的 `result`（含 `supported:false` 与 `reason`），所以调用方既能看退出码，也能看内核原话。

判读规则：**退出码是行为依据**；`data.supported` 是内核原话的来源，两者现在不会互相打架。

---

## 9. 未做（明确不在本文档的承诺范围）

| 项 | 状态 | 依据 |
| --- | --- | --- |
| TUI（终端图形界面） | **未做**，按 §11 **Q4a** 单独立项（W10.6），不在 CLI 主线 | 本二进制没有任何 TUI 依赖或入口 |
| `mcp-batch <file.jsonl>` | **未做**（§4.4 标为可选项） | `help --json` 无此命令；批量调用仍需逐条 `mcp-call` |
| `--session-dir <dir>` | **未做**（§4.6 可选项） | 无跨进程状态持久化：每个进程一个新内核（§6.1 第 5 条） |
| `watch <file>` | **未做**（§4.6 可选项，面向人类） | 无文件监听命令 |
| shell 补全（bash/zsh/pwsh） | **未做** | W10.7 里程碑里列过，本仓库未生成补全脚本 |

---

## 10. 平台注记

1. **Windows 控制台 UTF-8**：中文/日文输出在 `cmd.exe` 的默认代码页下会乱码。先 `chcp 65001`（或 `set PYTHONIOENCODING=utf-8` / `$OutputEncoding` 视宿主而定）再跑。JSON 本身始终是 UTF-8 字节，乱码只发生在终端显示层。
2. **CJK 文本**：`error.detail`/`reason` 里会出现中文原句（例如 `rollback` 的 `detail`），这是内核/CLI 有意保留的，不去转义、不转拼音；下游解析器请按 UTF-8 解码。
3. **`serve` 不是「单 JSON」命令**：`serve_blocking` 自己打一行 legacy 播报（`server.rs:546` 的 `println!`，实测 `AETHER-CAD Live Kernel Server listening on http://127.0.0.1:7899`），其余提示走 stderr。因此 `serve` 的 stdout **不是**一个 JSON 文档——这是 CLI 契约明确记录的例外（它本来就是阻塞的人类/服务入口，不是 AI 命令）。端口不是 7878 时，预构建 UI bundle 的 API base 仍指向 7878（stderr 会提示这一点）。
4. **`mcp-stdio` 的 stdout 是协议流**：不要在同一管道里混入任何 CLI 输出；循环结束（stdin EOF）时故意零字节收尾。
5. **`--open` 在 `serve` 下是空操作**：真正的自动开窗只在旧式 `aether-app --serve <port> --open` 分支里（`apps/desktop-shell/`），`serve --open` 会在 stderr 明说「没做」，绝不假装开了窗。
6. **路径**：`--out` 的父目录不会被创建（写错就是 exit 5）。Windows 下建议用正斜杠或引号包裹的绝对路径。

---

## 11. 发布形态（§11 四个已定决策：哪些已是代码事实、哪些是发布动作）

- **单 exe（已是代码事实）**：CLI、HTTP、MCP stdio、装配构建器都在同一个 `aether-app.exe` 里（D-CLI-1）。没有第二个二进制、没有 Node/浏览器依赖。
- **Q1b — 发布时附一份 `aether.exe` 同名副本（发布动作；仓库内没有做这件事的脚本）**：二进制本身已经满足——`argv[0]` 不参与任何判断（`main.rs` 只看 `argv[1]`），把**同一份字节**复制成 `aether.exe` 之后，`aether eval …` 与 `aether-app eval …` 行为完全相同。复制这一步属于发布流程：`scripts/`、`tools/` 里没有产出该副本的打包脚本，发布者手工附上即可（不是两套实现）。
- **Q2c — 双击仍是 WebUI（未改动）**：桌面双击入口是 `apps/desktop-shell/aether-workbench.bat`，它执行 `aether-app --serve 7878 --ui --open`；本轮 CLI 没有碰这条交付链。别把「无参数直接运行 exe」当成 WebUI：那条路径是旧的 demo 打印，不是本文档描述的命令面。
- **Q3a — JSON 默认 compact（已实现）**：`--pretty` 给人（§5）。
- **Q4a — TUI 单独立项（未做）**：本轮 CLI 不含 TUI（§9）。

---

## 12. 复现本文档的全部实测

```bash
cd /g/newcad
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'

cargo build -p aether-app
./target/debug/aether-app.exe help --json            # 24 条命令（本文档 §2 的来源）
./target/debug/aether-app.exe version
./target/debug/aether-app.exe health
./target/debug/aether-app.exe eval --source 'let a = '                  # exit 3
./target/debug/aether-app.exe import                                    # exit 2（缺位置参数）
./target/debug/aether-app.exe export dxf --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);' --out x.dxf   # exit 4
./target/debug/aether-app.exe export stp --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);' --out missing/x.stp  # exit 5

# §7：一个进程里共享工作区（anchors add → anchors list）
mkdir -p .cli-demo
cat > .cli-demo/shared.json <<'JSON'
{"commands": [
  ["anchors", "add", "--id", "@A1", "--feature", "base", "--faces", "2,7", "--normal", "0,0,1"],
  ["anchors", "list"]
]}
JSON
./target/debug/aether-app.exe script .cli-demo/shared.json           # exit 0，results[1].data.anchor_count = 1

cargo test -p aether-app --test wp_w10_cli_docs      # C8：文档 ↔ 代码一致性
```

---

## 13. 参考

| 文件 | 用途 |
| --- | --- |
| `docs/CLI_PLAN.md` | 计划/ADR/验收矩阵（§4 命令面、§5 JSON 契约与退出码、§6 C8、§7.1 AI 契约、§9 里程碑、§11 决策） |
| `docs/cli_parity.json` | 90 条 UI 命令的机器可读映射（covered/not_applicable/deferred + 理由 + 计数规则） |
| `crates/aether-app/src/cli/mod.rs` | 信封、`schema_version`、`BOOLEAN_FLAGS`、`OutKind`/退出码、命令目录、`write_atomic` |
| `crates/aether-app/src/cli/kernel.rs` | `eval`/`steps`/`snapshot`/`health` |
| `crates/aether-app/src/cli/delivery.rs` | `export`/`import`/`serve` |
| `crates/aether-app/src/cli/ai.rs` | `capabilities`/`mcp-call`/`mcp-stdio` |
| `crates/aether-app/src/cli/selection.rs` | `params`/`rollback`/`measure`/`mass`/`dfm`/`interference`/`audit`/`anchors`/`scan` |
| `crates/aether-app/src/cli/script.rs` | `script`（W10.5：文件形态、共享上下文、失败语义，§7） |
| `crates/aether-app/src/cli/edit.rs` | `edit`（WP-19.1：WP-20.3 无损重写器的一级命令，§6.3） |
| `crates/aether-app/src/cli/live.rs` | `--live`/`--session`/`--headless`/`AETHER_LIVE` 与会话发现（WP-19.1，§6.3） |
| `crates/aether-app/src/cli/ui/{mod,commands}.rs` | `ui` 命令族（state/camera/style/section/stage/panel/tab/select/exec/undo/redo/screenshot） |
| `crates/aether-app/src/{session_hub,jobs}.rs` | `SessionHub`（多文档 + 统一 Undo/Redo + SSE 总线 + GUI 镜像）与异步作业队列 |
| `crates/aether-app/src/routes/**` | 模块化路由（`session`/`ui`/`edit`/`sketch` + 为 Phase 20–24 预留的 `assembly`/`drawing`/`sheetmetal`/`fea`/`eval`） |
| `crates/aether-app/src/server.rs` | `dispatch_http` 接缝（`:30`）与全部路由；`serve_blocking`（`:544`） |
| `crates/aether-app/tests/wp_w10_cli_docs.rs` | C8：本文档与 `help --json`/退出码/parity 的机器比对 |
