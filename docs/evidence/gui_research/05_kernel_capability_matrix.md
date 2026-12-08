# 05 内核能力 → UI 映射矩阵（只读调研 · 诚实映射基线）

> 任务：把「内核现在到底能提供什么」精确摸清，并为每个能力给出 UI 落点与缺口。
> 约束：只读 `G:\newcad` 主树（不读 `.worktrees/`），**未改任何代码**，唯一写入本文件。
> 仓库基线：`master @ 7a9e579`（2026-12-08）。证据格式统一为 `相对路径:行号`（行号以本基线为准）。
> 姊妹文档：[01_current_ui_audit.md](01_current_ui_audit.md)（现状 UI 审计）、[02_macos_design_language.md](02_macos_design_language.md)、[03_industrial_cad_ux_patterns.md](03_industrial_cad_ux_patterns.md)。本文只负责**内核→UI 的契约侧**，UI 缺陷细节不重复 01。

---

## 0. 口径与结论摘要

### 0.1 状态词表（本文全篇使用）

| 状态 | 含义 | 判定证据要求 |
|---|---|---|
| **live** | 产品默认构建下，有专用 HTTP 路由或 `/api/mcp` 工具，对"典型句柄"返回真实数据 | 路由/工具实现 + 已提交测试 |
| **degraded** | 能用，但结果带明确限制/理想化/近似，且后端自身在 payload 里声明 | payload 中的 `degraded`/`idealization`/`not_covered` 字段 |
| **refused** | 出入口存在，但在特定条件下**显式拒绝**（4xx/5xx/MCP `supported:false`），绝不返回假数据 | 拒绝分支代码 + 测试断言 |
| **library-only** | 能力在 crate 里有实现与测试，但 `aether-app`/`aether-mcp` **没有链接或没有入口** → 产品不可达 | `Cargo.toml` 依赖 + 调用点 grep |
| **absent** | 代码层面不存在该能力 | 全仓 grep 无实现 |

> **口径提醒（项目既有）**：默认构建 = 产品默认 = `occt` feature 打开（`crates/aether-app/Cargo.toml:12-23`，D-032/M18）；`analytic` 是 `--no-default-features` 的库级路径，二者能力**不可混用**（[CAPABILITY_SCOPE.md:23-25](../../CAPABILITY_SCOPE.md)）。本文所有"live/degraded/refused"默认指**产品默认构建**，analytic 差异单独标注。

### 0.2 一句话结论

1. **HTTP 面很窄、MCP 面很宽**：`dispatch_http` 只有 **14 条 API match 分支**（13 类 API 能力 + 1 条 `OPTIONS` 通配；落在 **15 个 path 字面量**上，`/api/import/step`、`/api/import/iges` 是别名；另有静态 UI 1 条 + 404 兜底），但 `POST /api/mcp` 是通用 JSON-RPC 通道，背后挂着 **29 个 MCP 工具**（`crates/aether-mcp/src/tools.rs:125-467`、`:2083-4224`）。UI 要"少打洞多办事"，要么复用 `/api/mcp`，要么把这 5 类高频能力固化成专用路由（见 §4）。
2. **建模 DSL 是能力真身**：30 个已实现算子 + 4 个显式拒绝算子，选择器有 14 种写法；但**装配 DSL 在 `/api/evaluate` 被显式拒绝**（`crates/aether-lang/src/evaluator.rs:134-161`），装配/BOM/干涉/钣金/标准件库/FEA 全部是 **library-only**。
3. **导出通道"按句柄归属分裂"**：STEP/STL 任何句柄都能导；IGES/HLR SVG/HLR DXF/顶视图/参数化图纸/精确剖面/连续性/曲率/SDF 晶格**只对 analytic-owned 句柄可用**，OCCT-owned 句柄（倒角/抽壳/布尔/NURBS/齿轮/螺纹之后）→ 501 或 `supported:false`（`crates/aether-mcp/src/tools.rs:3781-3898`、`crates/aether-app/tests/wp_k5_default_occt.rs:256-300`）。
4. **UI 现在最危险的不是"缺功能"，而是"假指标/假按钮"**：3D Git Diff 硬编码 `+4,200 mm³`（`Git3DDiffView.tsx:15`）、Class-A Zebra 只是线框材质（`Viewport3D.tsx:196-205`）、2D Sketch 只是俯视相机（`Viewport3D.tsx:127-133`）、`.DXF` 按钮打的是**钣金展开**通道、当前固件下恒 501（`crates/aether-app/src/server.rs:256-268`、`crates/aether-mcp/src/tools.rs:3743-3747,3941`）。见 §6 红线清单。

---

## 1. 总账（数字先钉死）

| 项 | 数量 | 证据 |
|---|---|---|
| HTTP API match 分支 | **14**（13 类 API 能力 + `OPTIONS` 通配；另静态 UI 1 条 + 404 兜底） | `crates/aether-app/src/server.rs:31-540` |
| API path 字面量 | **15**（`/api/import/step`、`/api/import/iges` 为别名；导出 kind 另有 10 个） | 同上 |
| 导出 kind（`/api/export/:kind`） | **10**（stp, step, igs, iges, dxf, hlr_dxf, hlr_svg, stl, drawing_dxf, drawing_svg） | `crates/aether-app/src/server.rs:256-268` |
| 导出**通道**（bundle 内 channel key） | **9**（stp / igs / hlr_svg / hlr_dxf / top_view_dxf / drawing_dxf / sheetmetal_dxf / stl / three_mf_base64）；其中路由可选 6 + drawing_* 2 专用，`top_view_dxf`/`three_mf_base64` **无路由**，只能走 `/api/mcp` | `crates/aether-mcp/src/tools.rs:3934-3944` |
| MCP 工具 | **29** | `crates/aether-mcp/src/tools.rs` 中 `name: "aether_…"` 29 处（`:128-467`） |
| MCP JSON-RPC 方法 | 6（initialize / tools/list / tools/call / resources/list / prompts/list / notifications/initialized） | `crates/aether-mcp/src/server.rs:17-92` |
| DSL 已实现算子（含别名） | **30** | `crates/aether-lang/src/evaluator.rs:2586-3048` |
| DSL 显式拒绝算子 | **4**（sheetmetal_flange / route_tube_ybc / unfold_dxf / export_stp） | `crates/aether-lang/src/evaluator.rs:3020-3026,3052-3083` |
| 选择器谓词（DSL 写法） | **14 种叶子写法** ↔ 契约 13 个变体（含 And/Or/Not） | `crates/aether-lang/src/parser.rs:966-1051`；`crates/aether-contracts/src/lib.rs:110-160` |
| 单位后缀 | 8（mm, cm, m, in, deg, rad, N, MPa）+ 无后缀 | `crates/aether-lang/src/lexer.rs:299-316` |
| 工艺/DFM 规则码 | CNC 4 + MOLD 1 + TOL 3 | `crates/aether-assembly/src/dfm.rs:148-371` |
| 标准件（MCP 目录） | **29 行**（ISO 4762 M3–M12 / ISO 4032 / ISO 7089 / ISO 15） | `crates/aether-mcp/src/catalog.rs:161-202` |
| 标准件（`aether-standards` 库） | **63 行**（库级，产品不可达） | `crates/aether-standards/tests/wp_i6_catalog.rs:31,164` |

---

## 2. ① HTTP API 契约表

### 2.1 传输层语义（所有路由共用）

| 项 | 行为 | 证据 |
|---|---|---|
| 监听地址 | `127.0.0.1:<port>`，默认 **7878**（UI bundle 的 base URL 烘焙为 7878，换端口只提示不修复） | `crates/aether-app/src/main.rs:225-256`、`apps/workbench-ui/src/config/runtime.ts:11` |
| `OPTIONS <任意 path>` | **204** + 空 body（不区分 path，永不 404） | `crates/aether-app/src/server.rs:31-33` |
| `HEAD` | 仅**静态 UI** 支持（复用 GET body 长度，写头不写 body）；**API 路由不支持 HEAD**（落到 404 分支，但连接层仍会按 HEAD 丢 body） | `crates/aether-app/src/ui.rs:116-142`、`crates/aether-app/src/server.rs:1103-1141` |
| CORS | 仅当 `Origin` 的 host 是 `localhost` / `127.0.0.1` 时回显 `Access-Control-Allow-Origin: <origin>`；其余只回 `Vary: Origin`。**永不 `*`**；允许方法 GET/POST/DELETE/OPTIONS，允许头仅 `Content-Type` | `crates/aether-app/src/server.rs:1009-1020,1093-1101` |
| body 上限 | **16 MiB** → 413；header 上限 **64 KiB** → 431 | `crates/aether-app/src/server.rs:1006-1007,1069-1071,1035-1037` |
| 连接语义 | 每条连接处理一个请求，`Connection: close`；`serve_blocking` 每连接一线程 | `crates/aether-app/src/server.rs:544-553,1128-1141` |
| 状态码 → reason | 200/201/204/400/404/**409**/413/**422**/431/**501**/**502**，其余 `_ => "Error"`（**没有 500 文案**） | `crates/aether-app/src/server.rs:1113-1126` |
| 未知路由 | **404** `{"error":"Not found"}`；`/api` 前缀永不被 UI 处理器吞掉 | `crates/aether-app/src/server.rs:540`、`crates/aether-app/src/ui.rs:120-124` |

### 2.2 路由契约表（13 条 API + 内嵌 UI）

| # | Method | Path | Request 形状 | Response 形状（成功） | 状态码 / 错误语义 | 证据 |
|---|---|---|---|---|---|---|
| 1 | GET | `/api/health` | — | `{"status":"ok","kernel":"AETHER-KERNEL-L6"}`（**无版本、无后端类型、无能力清单**） | 200 | `server.rs:44-47` |
| 2 | POST | `/api/evaluate` | `{"source_code": string, "include_mesh"?: bool}` | `{"snapshots":[ConstructiveStepSnapshot…], "parameters":[UiParameterContract…], "evaluation": <JSON-RPC envelope>, "mesh_included": bool, "mesh_omitted_reason"?, "mesh_hint"?, "response_budget_exceeded"?}` | 400 非法 JSON / 缺 `source_code`；**422** 求值失败 + `stale_state_cleared:true` + 清空旧快照/最终句柄/源码；200 正常 | `server.rs:48-163` |
| 3 | GET | `/api/anchors` | — | `{"anchors":[SpatialAnchorContract…], "count": n}` | 200 | `server.rs:172-178` |
| 4 | POST | `/api/anchors` | `SpatialAnchorContract`（7 字段，见 §3 契约） | `{"anchor": <已存 contract>, "count": n}` | 400 contract 不合法（逐字段可操作报错）；**409** `anchor_id` 重复（身份即唯一键，不覆盖） | `server.rs:179-215,983-1004` |
| 5 | DELETE | `/api/anchors/{anchor_id}` | —（path 段做 percent-decode，`@`→`%40`） | `{"deleted": id, "count": n}` | 404 不存在 | `server.rs:216-235,960-976` |
| 6 | GET | `/api/snapshot/{i}/binary` | — | `application/octet-stream`：**64 B 头 + 零拷贝数组**（布局见 §2.4） | 404（非数字/负数/越界一律 404，**不做 0 兜底**） | `server.rs:236-249,1143-1205` |
| 7 | POST | `/api/export/{kind}` | `{}` 或 `{"part_name"?}`（**只有 `part_name` 被读取**；`use_ap242` 由 HTTP 层**硬编码 true**，不读请求；drawing_* 额外读 material/date/drawing_number/revision/section_axis/section_offset_mm/include_iso） | 文本 / SVG 字节（`text/plain` 或 `image/svg+xml`） | 400 未知 kind / 非法 JSON；**502** 工具失败；**409** `supported:false` 显式拒绝；**501** 通道字节为空（`unavailable[channel]` 作原因） | `server.rs:250-331,853-957`（`use_ap242` 硬编码见 `:289`） |
| 8 | POST | `/api/scan` | `aether_parameter_sweep` 参数对象：`source_code`, `table` 或 `ranges`（二者互斥），可选 `density_kg_m3` / `max_configs` | `{"config_count","ok_count","error_count","evaluated_ok_count","distinct_volume_count","mesh_included":false,"configs":[每行 {index,params,ok,volume_mm3,…}]}`（已剥掉 MCP `content` 外壳） | 400 非法 JSON / 非对象 / dispatch Err / `supported:false`（`hint` 随附）；**单行失败仍 200**（该行 `ok:false` + 原因） | `server.rs:338-374`；`aether-mcp/src/design_table.rs:525-598,649-770` |
| 9 | POST | `/api/drawing/summary` | drawing 请求对象（同上可选字段） | `{"supported":true,"part_name","material","date","drawing_number","revision","scale_denominator","view_count","section_present","section_offset_mm","dimension_count","dimensions":[{label,kind,view,value_mm,measured_value_mm,residual_mm,source}],"unmatched_seeds","match_tolerance_mm","skipped_sources",…}` | **409**：无已求值实体 / OCCT-owned 句柄无 analytic B-Rep / 源码无 `@param` 长度或草图 distance 约束（"否则只能编造尺寸"）/ 源码解析失败；400 非法 JSON | `server.rs:378-419,853-923` |
| 10 | POST | `/api/import/stp` 与 `/api/import/step` | ①**raw ISO 10303-21 字节**（首非空白字节 ≠ `{`）；②JSON 恰含 `path`/`step_base64`/`step_text` **之一**，可选 `activate`（默认 true） | STEP 导入结果：`handle, payload_bytes, representation, degraded, degraded_reason, accuracy, schema, schema_declaration, volume_mm3, surface_area_mm2, centroid_mm, bbox_min/max, is_watertight, face_count, edge_count?, edge_count_unavailable_reason?, activated` | 400 空 body / 非法 JSON / 字段数≠1；**422** 导入失败或 `supported:false`（非 OCCT 构建**显式拒绝**，理由引用 NIST 实测）；200 成功 | `server.rs:434-512`；`aether-mcp/src/tools.rs:1453-1602` |
| 11 | POST | `/api/import/dxf` | ①raw DXF 字节；②JSON 恰含 `path`/`dxf_text`/`dxf_base64` 之一，可选 `endpoint_tolerance_mm`/`chord_tolerance_mm`/`layers` | **草图 profile**（不产生 solid）：`format:"DXF", profile_representation:"EXACT_LINE_AND_ARC_PROFILE", degraded, degraded_reason, accuracy, profile_count, region_count, hole_count, area_mm2, bbox_min/max, perimeter_mm, entity_counts, layer_counts, skipped_*, acad_version, insunits_code, source_units, length_scale_to_mm, workspace_effect:"none…", loops[], extrusion_profiles[]` | 400 空 body/非法 JSON/字段数≠1；**422** 无法成 profile（开链/自交/三路交点/未知实体）；200 成功 | `server.rs:525,602-700`；`aether-mcp/src/tools.rs:1785-1898` |
| 12 | POST | `/api/import/igs` 与 `/api/import/iges` | 同上（键 `iges_text`/`iges_base64`） | **曲线/草图 profile**：`curve_count, line_count, arc_count, nurbs_curve_count, composite_*, transformation_count, not_converted_curve_count, skipped_entity_type_counts, bbox_*, total_length_mm, closed_loop_count, planar_profile_available, area_mm2?(可 null), sections{…}, declaration_mismatch, source_units…, workspace_effect:"none…"` | 400 / **422**；type 126 B-spline **计数但不转换**（进 `degraded_reason`） | `server.rs:526-528,602-700`；`aether-mcp/src/tools.rs:1903-2042` |
| 13 | POST | `/api/mcp` | 任意 JSON-RPC 2.0 请求（`initialize`/`tools/list`/`tools/call`/`resources/list`/`prompts/list`） | JSON-RPC 响应 envelope | 400 非法 JSON；**注意：JSON-RPC 错误（含工具失败）仍返回 HTTP 200**，错误在 body 的 `error{code:-32000,message}`；未知方法 `-32601` | `server.rs:529-539`；`aether-mcp/src/server.rs:17-92` |
| 14 | GET/HEAD | `/`、`/index.html`、`/ui`、`/ui/`、`/assets/*` | — | 内嵌 Workbench bundle 字节（`index.html` 539 B + 3 assets；构建期 sha256 指纹校验） | 200；未内嵌时服务**显式占位页**（不静默假绿）；`..`/`\`/`//` 拒绝 | `crates/aether-app/src/ui.rs:20-27,33-35,104-142`；`docs/evidence/waves/WP-I5/REPORT.md:22-30` |
| — | * | 其它 | — | `{"error":"Not found"}` | 404 | `server.rs:540` |

### 2.3 `/api/export/:kind` → 通道 → 真实可用性（**UI 最易踩的坑**）

| kind | bundle channel | Content-Type | 真实可用性（产品默认构建） | 证据 |
|---|---|---|---|---|
| `stp` / `step` | `stp` | text/plain | **恒可用**（有已求值实体）；AP242 由 writer 决定，响应的 `schema` 是回读 `FILE_SCHEMA` 的**实测值** | `server.rs:262,318-330`；`aether-mcp/src/tools.rs:3628-3673,3913-3928` |
| `stl` | `stl` | text/plain | **恒可用**（ASCII STL，来自交付网格） | `aether-mcp/src/tools.rs:3675-3676` |
| `igs` / `iges` | `igs` | text/plain | **仅 analytic-owned 句柄**；OCCT-owned → `unavailable["igs"]` → **501** | `aether-mcp/src/tools.rs:3781-3898`；`tests/wp_k5_default_occt.rs:268-281` |
| `hlr_svg` | `hlr_svg` | image/svg+xml | 同上，**仅 analytic-owned** | 同上 |
| `hlr_dxf` | `hlr_dxf` | text/plain | 同上，**仅 analytic-owned** | 同上 |
| `dxf` | **`sheetmetal_dxf`** | text/plain | **当前恒 501**：bundle 里 `sheetmetal_dxf` 硬编码 `Value::Null`，`unavailable` 恒有原因（实体无板厚/折弯属性）。**这是"钣金展开"通道，不是工程图 DXF** | `aether-mcp/src/tools.rs:3743-3747,3941`；`server.rs:264,318-329` |
| `drawing_dxf` | 专用处理（不走 bundle） | text/plain | **可用但有前置**：需已求值 + analytic-owned + 至少一条 `@param` 长度或草图 `distance` 约束 + 尺寸能锚定到实测 3D 量；否则 **409** | `server.rs:256-258,853-957` |
| `drawing_svg` | 专用处理 | image/svg+xml | 同上 | 同上 |
| — | `top_view_dxf` / `three_mf_base64` | — | **无 `/api/export` kind**，只能走 `/api/mcp` 的 bundle | `aether-mcp/src/tools.rs:3934-3944` |

> **给 UI 的直接结论**：现在 header 的 `.DXF` 按钮（`App.tsx:178-183` → `backendClient.ts:29` 的 `"dxf"`）打到的是**钣金展开通道**，在当前固件上**必然失败**；工程图 DXF 必须改调 `drawing_dxf`（或先调 `/api/drawing/summary` 展示尺寸再导出）。`.IGS`/`.SVG` 也只在"当前句柄是 analytic-owned"时可用，需动态禁用而非常亮。

### 2.4 `/api/snapshot/:i/binary` 二进制包布局（64 B 头 + 数组）

`crates/aether-app/src/commands.rs:5-23,51-95`；前端解码器 `apps/workbench-ui/src/api/backendClient.ts:130-215`。

| offset | 字段 | 类型 | 说明 |
|---|---|---|---|
| 0 | `magic` | u32 LE | `0x41455448` = "AETH"（`commands.rs:65`） |
| 4 | `version` | u32 | 1 |
| 8 | `step_index` | u32 | 快照步号 |
| 12 | `vertex_count` | u32 | `positions.len()/3` |
| 16 | `index_count` | u32 | `indices.len()` |
| 20 | `triangle_count` | u32 | `triangle_face_ids.len()` |
| 24 | `edge_polyline_float_count` | u32 | `edge_polylines.len()`（f32 个数） |
| 28 | `has_ghost_mesh` | u32 | 0/1 |
| 32 | `ghost_vertex_count` | u32 | 幽灵工具（布尔工具体）顶点数 |
| 36 | `ghost_index_count` | u32 | 幽灵索引数 |
| 40 | `volume_after_mm3` | f64 | 该步体积 |
| 48 | `volume_delta_mm3` | f64 | 体积增量 |
| 56 | `reserved_padding` | u32×2 | 补足 64 B（`const _: () = assert!(size_of == 64)`，`commands.rs:23`） |
| 64… | `positions` f32×3V | | 主实体顶点 |
| … | `normals` f32×3V | | 法向 |
| … | `dist_to_intersection` f32×V | | 交线距离（SDF 用） |
| … | `indices` u32×I | | 三角索引 |
| … | `triangle_face_ids` u32×T | | 三角形→Face ID（**点选/拾取唯一依据**） |
| … | `edge_polylines` f32×E | | 边折线 |
| … | ghost 四组 | f32/u32 | 同一顺序（positions/normals/dist/indices，**无 face ids/edges**） |

> 头里**没有** bbox / faces / edges / watertight / 质量字段——那些只在 `/api/evaluate` 的 JSON 快照里。UI 若只拉二进制包，就拿不到面元数据（拾取后的法向/面积/特征来源）。

### 2.5 `/api/mcp` 的 JSON-RPC 契约（29 工具的总入口）

| 方法 | 请求 | 响应 | 备注 | 证据 |
|---|---|---|---|---|
| `initialize` | `{}` | `protocolVersion:"2024-11-05"`, capabilities{tools,resources,prompts}, serverInfo | — | `aether-mcp/src/server.rs:27-38` |
| `tools/list` | `{}` | `{"tools":[{name,description,inputSchema}…]}`（29 条） | 描述即"官方能力声明"，UI 的 tooltip 可复用 | `server.rs:39-51` |
| `tools/call` | `{"name":"aether_…","arguments":{…}}` | 成功：工具 payload + `content:[{type:"text"}]`；失败：JSON-RPC `error`（**HTTP 仍 200**） | 工具自身用 `supported:false/status:"unsupported"` 表达"不会"，用 `status:"degraded"/source:"mock"` 表达降级 | `server.rs:52-56`；`aether-mcp/src/honesty.rs:36-90` |
| `resources/list` | `{}` | 声明 3 个资源（`aether://workspace/source.aether` / `snapshots` / `spatial_anchors`） | **只有 list，没有 `resources/read`** → 声明了却读不到（诚实缺口，见 §6） | `server.rs:57-63`（全仓无 `resources/read`） |
| `prompts/list` | `{}` | 声明 3 个 prompt 名 | 同样**没有 `prompts/get`** | `server.rs:64-70` |
| 其它 | — | `error{code:-32601}` | — | `server.rs:71-77` |

### 2.6 现有前端调用面（`backendClient.ts` / `cadStore.ts` 实际用了什么）

| 前端方法 | 后端 | 触发 | 证据 |
|---|---|---|---|
| `health` | GET `/api/health` | 启动探测 / header 按钮 | `apps/workbench-ui/src/api/backendClient.ts:258-266`；`cadStore.ts:404-422` |
| `evaluate` | POST `/api/evaluate`（**只传 source_code，从不传 include_mesh**） | 源码每次按键、参数每次拖动 | `backendClient.ts:268-284`；`cadStore.ts:284-341,424-480` |
| `fetchSnapshotMesh` | GET `/api/snapshot/:i/binary` | 切步（失败回落 JSON 网格） | `backendClient.ts:286-293`；`cadStore.ts:482-518` |
| `fetchSpatialAnchors` / `createSpatialAnchor` / `deleteSpatialAnchor` | GET/POST `/api/anchors`、DELETE `/api/anchors/:id` | 视口挂载 / Alt 拖拽笔刷 / chip × | `backendClient.ts:295-331`；`cadStore.ts:528-593` |
| `exportManufacturing` | POST `/api/export/{stp,igs,dxf,hlr_dxf,hlr_svg,stl}` 中 4 个（stp/igs/dxf/hlr_svg） | header 按钮 | `backendClient.ts:333-353`；`App.tsx:165-189` |

**前端完全没入口的 API 语义路由（6/13）**：`/api/scan`、`/api/drawing/summary`、`/api/import/stp\|step`、`/api/import/dxf`、`/api/import/igs\|iges`、`/api/mcp`；另在已接的 `/api/export/{kind}` 内，`drawing_dxf`/`drawing_svg`/`stl`/`hlr_dxf` 四个 kind 无按钮（`backendClient.ts:29` 的类型里有 stl/hlr_dxf，但 `App.tsx:165-189` 只渲染 stp/igs/dxf/hlr_svg）。`/api/mcp` 背后是 **29 个工具**（01 报告 §1.5 写的"8 个 MCP 工具"应为 29，见 `crates/aether-mcp/src/tools.rs:128-467`）。

---

## 3. ② DSL 能力表（`aether-lang`）

### 3.1 顶层声明（`crates/aether-lang/src/parser.rs:131-415`）

| 声明 | 语法要点 | 语义 / 限制 | 证据 |
|---|---|---|---|
| `@param(...)` + `param` | `@param(group="Body", min=40mm, max=250mm, step=0.5, upper_tol=0.02mm, lower_tol=0.0mm) param length = 100.0mm;`；`min/max/step/upper_tol/lower_tol` 只接受数字字面量（非数字**静默忽略**，`:197-247`） | 参数默认值必须带单位；公差可写 `+-0.02mm`（对称）或显式单侧；同一 `@param` 不能同时写 `+-` 与 `upper_tol/lower_tol`（`:221-229`）；两个偏差单位必须同量纲（`:252-273`） | `parser.rs:142-301`；`ast.rs:24-61` |
| `param`（无注解） | `param x = 50.0mm;` | 组名固定 `"Parameters"`；min/max 为**合成提示值** `default*0.1 .. default**`（`min=0.1, max=default*4+10`），`min_declared/max_declared=false`（S08：不是硬边界） | `parser.rs:302-346`；`ast.rs:30-38` |
| `sketch <name> { … }` | `point p = [x, y] [fixed]; line l(p1,p2); circle c(center, r) [fixed];` + 9 种约束 | 见 §3.5 | `parser.rs:347-357,586-723` |
| `surface <name> { … }` | **块内容被整体跳过**，kind 恒 `"G3Nurbs"` | 只是占位声明，无几何语义 | `parser.rs:358-367` |
| `let <name> = op(...) \|> op(...);` | 管道式特征流水线 | 一个 `let` = 一条 pipeline；未被消费的多个 root → 多体聚合快照 + `degraded`（D-046） | `parser.rs:368-384`；`evaluator.rs:2168-2234` |
| `part("NAME", solid=\|file=…)` | 装配入口 | **`/api/evaluate` 显式拒绝**（见 §3.9） | `parser.rs:388-391,424-500`；`evaluator.rs:134-161` |
| `mate("A","B", type="coincident\|offset\|angle\|parallel", …)` | 4 种约束 | 同上，被单件路径拒绝 | `parser.rs:392-395,502-549`；`ast.rs:166-201` |
| `@datum(letter="A")`、`@geometric_tolerance(kind="FLATNESS", zone=0.05mm, datum="A")` | PMI/GD&T | 只有这两个 tag 会映射成 AP242 PMI；其它 `@xxx` 落 `ignored` 并给原因 | `aether-lang/src/tolerance.rs:370-454` |
| 其它顶层 token | — | 编译错误，提示合法关键字清单 | `parser.rs:396-402` |

### 3.2 单位与数值（`crates/aether-lang/src/lexer.rs:299-316`）

| 后缀 | 契约单位 | 说明 |
|---|---|---|
| （无） | Dimensionless | 纯数合法（尺寸参数按 mm 读） |
| `mm` / `cm` / `m` / `in` | Millimeter / Centimeter / Meter / Inch | 长度 |
| `deg` / `rad` | Degree / Radian | 角度 |
| `N` / `MPa` | Newton / MegaPascal | 力/应力（FEA 输入用） |
| 其它后缀 | — | **编译错误**（曾静默当 dimensionless → mm，已修） |

### 3.3 算子全表（30 名，含别名）

**通用约定**：`positive_dimension` 要求参数名后的值 > 0 且有限；`non_negative` 允许 0；缺失参数走括号内默认值；参数单位可混用（`mm`/`cm`/`m`/`in` 会换算到 mm）。所有算子输出 `ConstructiveOpKind`，每个 pipeline step → 一条 `ConstructiveStepSnapshot`。

> **上游消费语义（重要）**：`extrude`/`revolve` 会把上游实体会做 `boolean_union`（`evaluator.rs:2608-2613,2629-2634`）；`boolean_*`/`drill_hole`/`counterbore`/`pattern_*`/`mirror`/`rib`/`translate`/`rotate`/`scale`/`fillet`/`chamfer`/`shell` **显式要求**上游（`cur_handle.ok_or(...)` / `transform_base`）；而**基本体、sweep、nurbs、gear、helix、thread、loft 会忽略上游 `cur_handle`**（直接返回新句柄）→ 与 §6.4 的"中间体静默丢失"缺口相关。

| 算子（别名） | 参数（默认值） | 输出 op_kind | 错误 / 限制 | 证据 |
|---|---|---|---|---|
| `box` | `dx=100mm, dy=80mm, dz=50mm` | Extrude | 尺寸必须 > 0 | `evaluator.rs:2587-2593` |
| `extrude` | `sketch="", distance=50mm, draft=0°, origin=[0,0,0], normal=[0,0,1]`；无 sketch 时 `width=100mm, depth=80mm` 走矩形 | Extrude / BooleanUnion（有上游时并集） | 草图 profile 只取闭合**线段环**；无环时退化为"顶点声明顺序"（见 §3.5 限制） | `:2594-2614` |
| `revolve` | `sketch="", angle=360°, axis_origin=[0,0,0], axis=[0,0,1]`；无 sketch 时 `inner_radius=10mm, outer_radius=30mm, height=40mm` | Revolve / BooleanUnion | — | `:2615-2635` |
| `sweep` | `sketch="", width=12mm, height=8mm, length=80mm, bend_offset=25mm` | SweepG2 | 路径是**硬编码三点 L 形**（`[0,0,0]→[len/2,0,0]→[len,bend,0]`），不是任意路径 | `:2636-2655` |
| `cylinder` | `radius=10mm, height=50mm, center=[0,0,0], axis=[0,0,1]` | Extrude | — | `:2656-2663` |
| `sphere` | `radius=20mm, center=[0,0,0]` | SurfacePrimitive | 契约 v3.5/D18 | `:2665-2670` |
| `cone` / `frustum` | `r1=20mm, r2=0mm, height=50mm, center, axis` | SurfacePrimitive | `r2=0` 退化锥合法 | `:2671-2680` |
| `torus` | `major_radius=40mm, minor_radius=10mm, center, axis` | SurfacePrimitive | — | `:2681-2688` |
| `nurbs_patch` | `control_net`（必填，见 `nurbs_input_from_args`）, `thickness=1mm` | NurbsPatch | 控制网校验在 backend，错误显式 | `:2695-2701` |
| `nurbs_surface` | `control_net`（闭合网） | NurbsSurface | 同上 | `:2702-2707` |
| `gear` / `involute_gear` | `module=2mm, teeth(整数必填≥1), pressure_angle(_deg)=20°, width=10mm, bore=0mm, profile_shift=0, backlash=0mm` | InvoluteGear | 非物理参数由 backend 拒绝；**变位齿轮体积口径 not_covered** | `:2713-2733`；[CAPABILITY_SCOPE.md:115](../../CAPABILITY_SCOPE.md) |
| `helix` / `helical_sweep` | `coil_radius=20mm, profile_radius=3mm, segments(整数)=96, pitch=10mm, turns=3, hand="right"` | HelicalSweep | `hand` 只接受 right/left/rh/lh | `:2734-2760` |
| `thread` / `metric_thread` | `diameter=8mm, pitch=1.25mm, length=5mm, hand="right"` | MetricThread | 真螺旋牙；**体积口径 not_covered**（端部相位 rel 8.5e-3） | `:2761-2783`；[CAPABILITY_SCOPE.md:115](../../CAPABILITY_SCOPE.md) |
| `boolean_union` | `base`(别名 `target`)=当前句柄 或 上游 `let`; `tool`=上游实体 或 内建盒 `dx=30mm,dy=30mm,dz=20mm,center` | BooleanUnion | 空/零体积结果显式 Err | `:2788-2807` |
| `boolean_intersect` | `base`, `tool` 或内建圆柱 `radius=40mm, depth=80mm, center=[50,40,-10]` | BooleanIntersect | 不相交/零间隙相切 → **显式错误**，不返回 0 体积实体 | `:2808-2820`；[CAPABILITY_SCOPE.md:86-98](../../CAPABILITY_SCOPE.md) |
| `boolean_subtract` | `base`, `tool` 或 `build_drill_tool` 参数 | BooleanSubtract | base 被吃光 → 显式错误 | `:2821-2830` |
| `drill_hole` / `hole_wizard` | `center=[50,40,0], diameter=20mm, depth=60mm, axis=[0,0,1]`；可选 `radius`；**`thread` 参数非空 → 显式错误**（不做光孔冒充螺纹） | BooleanSubtract | 必须有已有实体；螺纹要走 `metric_thread` 或图纸标注 | `evaluator.rs:1365-1388,2831-2836` |
| `counterbore` | `center=[50,40,0], cbore_diam=20mm, cbore_depth=8mm, bore_diam=10mm, bore_depth=50mm` | BooleanSubtract | 两次布尔 | `:2837-2855` |
| `pattern_circular` | `count=6 (≤32), pcd=80mm, hole_diam=8mm, center=[50,40,0], depth=55mm` | CircularPattern | 一次批量布尔（性能） | `:2856-2882` |
| `linear_pattern` | `count_x=3 (≤16), count_y=1 (≤16), spacing_x=25, spacing_y=25, hole_diam=6mm, origin=[20,20,0], depth=55mm` | LinearPattern | 同上 | `:2883-2908` |
| `mirror` | `plane_origin=[0,0,0], plane_normal=[1,0,0]` | BooleanUnion（**语义上不是布尔**，op_kind 借用） | 需已有实体 | `:2909-2915` |
| `translate` | `dx=0, dy=0, dz=0`（或位置参数） | Transform | 非有限值显式 Err | `:2922-2935` |
| `rotate` | `axis="z", angle=0°`（或位置参数） | Transform | 非有限角度显式 Err | `:2936-2946` |
| `scale` | `factor=1.0` | Transform | `factor` 必须有限且 > 0 | `:2947-2960` |
| `rib` | `thickness=6mm, length=40mm, height=25mm, origin=[20,37,50]` | BooleanUnion | 矩形筋板 + 并集 | `:2961-2976` |
| `fillet` | `target=<selector>`（必填语义选择器）, `radius=2mm` | Fillet | **实测不变量**：测出的圆角半径必须≈请求半径、体积必须减少；否则 Err；部分可行时给 `healing_warning`（D-023） | `:2977-3002` |
| `chamfer` | `target=<selector>`, `distance=1.5mm` | Chamfer | 同上（体积必须增加方向的检查） | `:3003-3012` |
| `shell` | `open_faces=<selector>`, `thickness=2mm` | ShellHollow | **已知缺陷**：局部壁厚不可行仍返回 Ok；"壳的壳"会 panic（not_covered §5.19） | `:3013-3019`；[PHASE16_REPORT.md:169](../../PHASE16_REPORT.md) |
| `loft_g3` / `blend_surface` | `width=100mm, depth=60mm, height=40mm, taper=0.65` | LoftClassA | 3 段硬编码截面，不是任意截面 loft | `:3027-3047` |

### 3.4 选择器（Zero-TNP 语义选择器）

写法规格：`faces(...)` / `edges(...)` / `vertices(...)`，谓词支持 `&&` / `||` / `!`，括号分组（`parser.rs:924-1051`）。

| DSL 写法 | 契约变体 | 语义 / 默认 | 备注 |
|---|---|---|---|
| `convex` / `concave` / `smooth` | `EdgeConvexity` | 边凸性 | `parser.rs:974-978` |
| `plane` / `cylinder` | `SurfaceKind(Plane/Cylinder)` | 面类型 | **只有 plane/cylinder 有语法**；`Sphere/Cone/Torus/NurbsFreeform` 契约存在但**无法写**（absent in DSL） |
| `normal ~ +Z` | `NormalParallel{angle_tol=5°, bidirectional=false}` | 单向法向，容差 **5°**（`NORMAL_PARALLEL_ANGLE_TOL_DEG`） | `parser.rs:50-52,981-989` |
| `normal_parallel(+Z)` / `(axis = +Z)` | 同上 | 同一语义的 plan 拼写 | `:994-1001,1119-1142` |
| `within_sphere([x,y,z], r)` / `(center=…, radius=…)` | `WithinSphere` | 代表点落在球内；半径必须 > 0 | `:1004-1007,1245-1290` |
| `within_box([min], [max])` | `WithinBox` | 代表点落在闭盒；`min>max` 是调用错误 | `:1009-1012,1340-1400` |
| `axis_max(+Z[, top_k = N])` / `axis_min(...)` | `AxisExtreme` | 缺省 `top_k=0` 哨兵 = **真极值集合**；显式 `top_k≥1` | `:1014-1015,1184-1236` |
| `parallel(+Z)` | `EdgeParallel` | 边方向与轴平行（5°） | `:1016-1024` |
| `from_feature("tag")` | `FromFeature` | 按产生该面的特征 tag 选 | `:1025-1038` |
| `adjacent_to(<selector>)` | `AdjacentToFaces` | 邻接面选择器 | `:1039-1044` |
| — | `AreaRange{min_mm2,max_mm2}` | **契约有、DSL 无语法、MCP 也无入口 → 实际不可达（absent）** | `aether-contracts/src/lib.rs:153-156`；`parser.rs:966-1051` 无 area |
| 未知谓词 | — | 编译错误并列出合法清单 | `parser.rs:1045-1050` |
| 未知轴 | — | 编译错误（曾静默当 +Z，已修） | `:1091-1096,1164-1171` |

**选择器的产品入口只有一个且被削薄**：MCP `aether_query_topology_selector` 只接受 `feature_name`，永远用 `domain=Faces` + `Any/FromFeature`（`aether-mcp/src/tools.rs:2339-2376`）→ UI 无法通过 HTTP 表达 `faces(normal ~ +Z && within_box(...))`，只能把选择器写进 `.aether` 源码里。

### 3.5 草图语法与限制（`parser.rs:586-723`；`evaluator.rs:1390-1568`）

| 项 | 支持 | 证据 |
|---|---|---|
| 实体 | `point name = [x, y] [fixed];`、`line name(p1, p2);`、`circle name(center, r) [fixed];` | `parser.rs:593-669` |
| 约束（解析） | horizontal / vertical / parallel / perpendicular / distance / coincident / tangent / symmetric / dist_line | `parser.rs:670-708` |
| 约束（求解） | 9 种都进了 `PlanarSketchSolver`（`aether-math/src/sketch_solver.rs:37-47`） | `evaluator.rs:1428-1502` |
| **限制 1** | 求解结果 `_res` **被丢弃**（不检查收敛/过约束/欠约束；solver 有 `SketchSolveResult{status,dof,max_residual,conflicting}` 但没被用） | `evaluator.rs:1506` |
| **限制 2** | 约束引用写错名字时 `if let (Some, Some)` **静默丢弃**该约束（不报错） | `evaluator.rs:1429-1501` |
| **限制 3** | 只有**闭合线段环**能成为 extrude/revolve 的 profile；`circle` 参与求解但**不进边界**；无闭环时**退化为按顶点声明顺序**连多边形 | `evaluator.rs:1515-1568` |
| **限制 4** | 未知约束关键字（如 `equal(...)`）被解析器当**实体名**吞掉（不报错）；`parser.rs:709-715` | 同上 |
| **限制 5** | `surface` 块被整体跳过 → 无曲面草图/3D 曲线能力 | `parser.rs:358-367` |

> **对 UI 的硬约束**：现在**不能**做一个"画圆的草图 → 拉伸成圆柱"的交互（圆不进 profile）。要么 UI 生成 `cylinder(...)` 算子，要么先补后端（profile 里支持圆/弧段）。同理，DXF/IGES 导入的 arc 轮廓只有 tessellate 后的 `extrusion_profiles` 计数，**没有坐标**（`aether-mcp/src/tools.rs:1733-1778`），无法直接喂给草图。

### 3.6 公差 / GD&T / PMI

| 能力 | 语义 | 入口 | 证据 |
|---|---|---|---|
| 参数公差带 | `param … +-0.02mm` 或 `@param(upper_tol=0.021mm, lower_tol=0.0mm)`；带宽参与 DFM/检验计划/图纸标注 | DSL；`aether_apply_code_patch` **校验但不返回**；`/api/evaluate` 的 `parameters` 只带 `tolerance_upper/lower` | `parser.rs:169-274`；`aether-lang/src/tolerance.rs:200-368`；`ast.rs:44-59` |
| 检验计划 | 按带宽自动选量具（≥0.2mm 卡尺 → <0.01mm CMM 全检），带 `method_basis`/`cost_class` | **仅 MCP** `aether_inspect_ast_and_params`（`inspection_plan`） | `aether-assembly/src/tolerance.rs:186-289`；`aether-mcp/src/tools.rs:2236-2290` |
| 最坏情况间隙 | 公差贡献叠加 → `worst_case_clearance` | **仅 MCP** `aether_check_dfm_manufacturability`（`worst_case_clearance`） | `aether-assembly/src/tolerance.rs:29-180`；`tools.rs:3122-3146` |
| GD&T PMI | `@datum(letter=…)` → `DATUM_FEATURE`；`@geometric_tolerance(kind=…, zone=…, datum=…)` → `GEOMETRIC_TOLERANCE`；写入 STEP AP242 | **导出时自动附加**（`/api/export/stp`、MCP bundle）；`pmi` 摘要只在 MCP bundle 里，HTTP 导出响应**不含** | `aether-lang/src/tolerance.rs:370-454`；`aether-mcp/src/tools.rs:3679-3741`；`server.rs:250-331`（只回字节） |
| PMI 未映射项 | 其它 `@tag` → `ignored` + 原因；参数无公差 → 不生成实体（不编造） | 同上 | `tolerance.rs:444-451`；`tools.rs:3727` |
| 图纸尺寸公差 | DXF `DIMENSION/TEXT` 带公差带；每维 `residual_mm` 必须≈0 | `/api/export/drawing_*`、`/api/drawing/summary`、MCP bundle | `aether-kernel/src/hlr_drafting.rs:1441-1540,1600-1620`；`server.rs:399-416`；`tools.rs:3813-3846` |

### 3.7 设计表 / 参数扫描（不是 DSL 语法，是 HTTP/MCP 参数）

| 项 | 说明 | 证据 |
|---|---|---|
| 两种编码 | `table`（`[{param:value},…]`、`{columns,rows}`、CSV 三行首行表头）或 `ranges`（`{w:[10,20]}` / `{w:{min,max,steps}}`），二者互斥 | `aether-mcp/src/design_table.rs:4,157-495,692-713` |
| 上限 | 默认 64 configs，硬上限 256，超限显式报错（不静默截断） | `design_table.rs:40-42,714-720` |
| 语义 | 在**私有 kernel** 上跑（不动工作区）；每行只回 volume/area/centroid/bbox/watertight/density/mass/inertia_available，**不回网格/快照** | `design_table.rs:737-745,497-521` |
| 失败语义 | 未知参数名/越界/非有限值 → 该行 `ok:false` + 原因，其余行继续；空表/未知参数整批拒绝 | `design_table.rs:711-735,525-577`；`server.rs:338-374` |
| 边界 | table 的 `source_code` 可覆盖工作区源码；装配模块会被单件路径拒绝 | `design_table.rs:649-656`；`evaluator.rs:134-161` |

### 3.8 DSL 明确不实现的算子（**必须显式报错，不能做成 UI 按钮**）

| 算子 | 后端/替代 | 证据 |
|---|---|---|
| `sheetmetal_flange` | 旧实现是"静默返回一个 box"（S10 缺陷），现在显式拒绝，建议用 `extrude + boolean_union` 或 assembly 库 | `evaluator.rs:3020-3026,3071-3075` |
| `route_tube_ybc` | 用 `sweep_profile` 显式路径 | `:3056-3060` |
| `unfold_dxf` | 无 DSL 展开实现；STEP 交付或 assembly 钣金 API | `:3061-3065` |
| `export_stp` | 导出是交付端点不是特征 | `:3066-3070` |
| 任意未知算子 | `Unsupported AetherScript pipeline operation '<op>'` | `:3048` |

### 3.9 装配 DSL（被单件路径显式拒绝）

| 项 | 事实 | 证据 |
|---|---|---|
| `part(...)` / `mate(...)` 解析 | 支持（内联 solid / STEP 文件；4 种 mate） | `parser.rs:388-395,424-549` |
| `/api/evaluate`（及 `aether_apply_code_patch`、设计表） | **422 / 工具错误**，原因明说"HTTP/MCP 装配入口尚未接线，单件路径会静默丢弃装配声明" | `evaluator.rs:134-161,359-361` |
| 真正的装配入口 | `aether_assembly::assembly::build_assembly(&ModuleAst, &HybridGeometryKernel)` → BOM + 逐 mate 残差 + STEP 层级导出 | `aether-assembly/src/assembly.rs:89-272` |
| 可达性 | **library-only**：`build_assembly` 要**具体** `HybridGeometryKernel`（产品默认是 `AutoKernel`），且全仓无 HTTP/MCP 调用点（只有 crate 自身测试/examples 调） | `assembly.rs:272`；`crates/aether-mcp/src/tools.rs:1-4`（只 import dfm/fea_lite/kinematics/tolerance） |

---

## 4. ③ 能力矩阵

> 列说明：**后端入口**（专用路由 / `/api/mcp` 工具 / library-only / 无）；**诚实状态**（§0.1 词表）；**现在 UI**（`有/无/有但假/有但常失败`）；**建议 UI 落点**。

### 4.1 建模（Modeling）

| 能力 | 后端入口 | 诚实状态 | 现在 UI 是否有入口 | 建议 UI 落点 | 证据 |
|---|---|---|---|---|---|
| 参数化单件建模（30 算子） | `POST /api/evaluate` | **live**（产品默认 OCCT 真 B-Rep；analytic 库级） | **有**（源码编辑器，只能手写 DSL） | 工具栏/特征面板（算子向导生成 DSL，不直接调 kernel） | `server.rs:48-163`；`evaluator.rs:2586-3048` |
| 基本体 box/cylinder/sphere/cone/torus | `/api/evaluate` | **live** | 无按钮（只能手写） | 工具栏：基本体下拉 + 对话框 → 生成 DSL | `evaluator.rs:2587-2688` |
| 拉伸/旋转/扫掠/放样 | `/api/evaluate` | **live（受限）**：sweep/loft 是硬编码路径/截面；sketch profile 只有闭合线段环 | 无 | 草图→特征面板；**扫掠/放样先按"受限"标注** | `evaluator.rs:2594-2655,3027-3047` |
| NURBS 控制网 | `/api/evaluate` | **degraded**（S1：周期节点/裁剪/多片拼接/SSI 不在范围） | 无 | P2：实验性入口 + 明确限制清单 | [CAPABILITY_SCOPE.md:113](../../CAPABILITY_SCOPE.md)；`evaluator.rs:2695-2707` |
| 齿轮/螺纹/螺旋 | `/api/evaluate` | **degraded**（真几何，但螺纹/变位齿轮**体积口径 not_covered**） | 无 | 标准件/机械特征面板，带 not_covered 徽标 | [CAPABILITY_SCOPE.md:115](../../CAPABILITY_SCOPE.md) |
| 布尔（并/交/差） | `/api/evaluate` | **live**（空交集/零间隙是显式错误） | 无（源码写） | 工具栏布尔 + 选择器选择 | `evaluator.rs:2788-2830` |
| 孔/沉孔/圆周阵列/线性阵列 | `/api/evaluate` | **live** | 无 | 工具栏"孔向导/阵列" | `evaluator.rs:2831-2908` |
| 圆角/倒角 | `/api/evaluate` | **live（有实测不变量）**；部分可行→`healing_warning` | 无（源码写） | 工具栏圆角/倒角 + 选择器 + 半径输入；**必须显示 warning** | `evaluator.rs:2977-3012`；`contracts/lib.rs` healing warning |
| 抽壳 | `/api/evaluate` | **degraded**（K10 已知缺陷：不可行仍 Ok；壳的壳 panic） | 无 | P1，先修 not_covered §5.19 再上按钮 | [PHASE16_REPORT.md:169](../../PHASE16_REPORT.md) |
| 变换 translate/rotate/scale | `/api/evaluate` | **live** | 无 | 工具栏变换 + 数值输入 | `evaluator.rs:2922-2960` |
| 镜像 | `/api/evaluate` | **live**（op_kind 借 BooleanUnion） | 无 | 工具栏镜像 + 基准面选择 | `evaluator.rs:2909-2915` |
| 多体工作区 | `/api/evaluate` 聚合快照 | **degraded**（`degraded:true`，单句柄≠compound） | 无标识 | 状态栏/特征树显示"多体聚合，不可导出为单实体" | `server.rs:92-101`；`tools.rs:2206-2233` |
| 材质/密度 | `POST /api/evaluate` 无此参数；MCP `aether_apply_code_patch` 有 `density_kg_m3` | **degraded**（默认结构钢 7850 假设，标 `density_source`） | 无 | 属性面板材质输入 + "假设值"徽标 | `tools.rs:2088-2124,2495-2512` |
| 特征回滚（时间线游标） | `/api/mcp` `aether_rollback_to_feature` | **live**（但只改服务端 `active_step_index`，不影响 UI 自己的时间线） | **有但假**：UI 时间线纯前端状态，从不通知后端 | 时间线选中变化时调用该工具（或新专用路由），并回读服务端游标 | `tools.rs:2291-2335,775-791` |
| 特征增删改（add/update/remove） | **无**（`/api/evaluate` 只接受整份源码） | **absent（后端）**；UI 的 `addFeature/updateFeature/removeFeature` 只改前端数组、**不重算** | **有但假**：改了不生效 | 禁用或改成"写回源码 → evaluate"事务 | `cadStore.ts:343-382` |
| 草图绘制 | DSL `sketch`（闭合线段环） | **degraded**（圆/弧不入 profile、约束静默丢弃、无收敛检查） | **有但假**：`2D Sketch` 只切俯视相机 | 重构为真草图模式前先补后端；否则标"实验性/仅预览" | `Viewport3D.tsx:127-133`；`evaluator.rs:1506,1515-1568` |

### 4.2 校验 / 分析（Validation & Analysis）

| 能力 | 后端入口 | 诚实状态 | 现在 UI | 建议 UI 落点 | 证据 |
|---|---|---|---|---|---|
| 几何健康审计（无效/退化布尔、sliver、non-manifold、圆角请求核验） | `/api/evaluate` 的 `evaluation.result.health_issues` + `/api/mcp` `aether_audit_geometry_health` | **live（含 UNKNOWN 三态）** | 无（只有自愈徽标） | 状态栏"问题数"徽标 → 问题面板（带 `status: unverifiable` 显示为未知） | `tools.rs:2183-2198,2678-2719`；`introspection.rs` |
| 圆角实测核验 | 同上 `fillet_checks` | **live**（`unverifiable` 是显式未知） | 无 | 问题面板逐圆角行 | `tools.rs:2706-2708` |
| 质量属性（体积/面积/重心/bbox/质量/惯量） | `/api/evaluate` 快照字段（**已内建**）；MCP `aether_mass_properties`（单实体） | **live/degraded**：质量依赖密度来源；**analytic 后端惯量 `null`**（显式不可用，不填 0） | **部分**：只显示体积 | 属性面板：体积/面积/质心/质量/惯量（惯量 unavailable 要写原因） | `contracts/lib.rs:586-690`；`tools.rs:2409-2516` |
| 点对点距离 | `/api/mcp` `aether_measure_spatial_distance` | **live（但只测两点坐标）** | 无 | 测量工具 P0：先支持"点两点 → 距离" | `tools.rs:2377-2408` |
| **面/边距离、夹角、半径测量** | **无**（kernel trait 无测量 API，`contracts/lib.rs:748+`） | **absent** | 无 | **必须新增后端**（见 §5 P0-2） | `contracts/lib.rs:748-1145`（无 measure fn） |
| 截面（精确平面剖切） | `/api/mcp` `aether_render_section_cut` | **refused on OCCT-owned / live on analytic**（返回 contours/area/perimeter/SVG） | **有但假**：Cut Z 是 three.js 客户端裁剪平面 | 视图模式"精确剖面"（走 MCP）；当前滑块改名"可视裁剪" | `tools.rs:2597-2677`；`Viewport3D.tsx:178` |
| 曲面连续性 G0/G1/G2 | `/api/mcp` `aether_evaluate_surface_continuity` | **live on analytic / refused on OCCT-owned**；**G3 不评估**（显式说明） | 无 | 分析面板（仅 analytic 句柄；G3 标未评估） | `tools.rs:2720-2845（G3 note）` |
| 曲率采样 / 斑马纹 | `/api/mcp` `aether_render_zebra_and_curvature` | **degraded**：曲率数值有；**`zebra.rasterized=false`（明确不提供斑马渲染）** | **有但假**：Class-A Zebra 只是 wireframe 材质 | 改标签为"线框"或接曲率数据渲染；**不得称 Zebra** | `tools.rs:2914-2918`；`Viewport3D.tsx:196-205` |
| 拓扑选择器查询 | `/api/mcp` `aether_query_topology_selector` | **degraded**：只能 `feature_name`，谓词能力被削薄 | 无（前端自己合成选择器字符串存 anchor） | **必须新增专用选择路由**（§5 P0-1） | `tools.rs:2339-2376`；`apps/workbench-ui/src/lib/semanticSelector.ts:10-30` |
| 空间锚点（选区数据） | 专用 `/api/anchors` + `/api/mcp` 读 | **live（纯数据存储，不是建模输入）** | **有**（Alt+拖拽） | 保留；标注"仅记录，不驱动重建" | `server.rs:172-235`；`tools.rs:2517-2535` |
| 几何自愈 | `/api/mcp` `aether_trigger_self_healing_loop` | **live（no-op 显式拒绝）**；产品级残余见 not_covered §5.8 | 无（只有"Self-Healed"徽标） | 问题面板按钮"应用修复"，显示 applied/noop | `tools.rs:4071-4160` |

### 4.3 制造 / DFM / 公差

| 能力 | 后端入口 | 诚实状态 | 现在 UI | 建议 UI 落点 | 证据 |
|---|---|---|---|---|---|
| DFM（3 轴 CNC / 注塑） | `/api/mcp` `aether_check_dfm_manufacturability` | **live**（工具本体）；**工具体/构造工具体显式拒绝**；`process` 只 2 种 | 无 | 制造性面板：工艺选择 + violations 列表 + 逐条原因 | `tools.rs:3061-3157` |
| DFM 容差可行性（DFM-TOL-001/002/000） | 同上（`tolerance_violations`） | **live** | 无 | 同上 | `aether-assembly/src/dfm.rs:125-200` |
| 最坏情况间隙 | 同上（`worst_case_clearance`） | **live**（需要调用方给贡献项） | 无 | 公差面板 | `aether-assembly/src/tolerance.rs:29-180` |
| 检验计划 | `/api/mcp` `aether_inspect_ast_and_params` | **live** | 无 | 公差/PMI 面板 | `tools.rs:2253-2288` |
| GD&T / PMI 写入 STEP | 导出时自动附加（`/api/export/stp`、MCP bundle） | **live（AP242 PMI 子集）**；HTTP 导出响应**不回 PMI 摘要** | 无 | 导出对话框显示 PMI 实体数；或前端走 MCP bundle | `tools.rs:3679-3741` |
| 2D 参数化图纸（DXF/SVG + 尺寸核验） | `/api/drawing/summary`、`/api/export/drawing_dxf\|drawing_svg` | **live（前置严格）**：需 `@param`/草图 distance、尺寸必须锚定实测 3D 值，否则 409 | 无 | 图纸工作区：预览 summary → 导出；未匹配尺寸要显式告警 | `server.rs:378-419,853-957` |
| HLR 三视图 SVG/DXF + 顶视图 DXF | `/api/export/hlr_svg\|hlr_dxf`（顶视图仅 MCP bundle） | **refused on OCCT-owned / live on analytic** | 有 2 个（SVG；DXF 无按钮） | 图纸工作区；按句柄归属动态禁用 | `tools.rs:3781-3898` |
| 图纸尺寸实测残差 | `dimensions[].residual_mm`、`match_tolerance_mm` | **live** | 无 | 图纸校验清单（残差超容差 → 红） | `server.rs:399-416` |
| 精确剖面图（SVG） | `/api/mcp` `aether_render_section_cut`（`svg` 字段） | 同 4.2 剖面 | 有但假（客户端裁剪） | 图纸/分析面板 | `tools.rs:2637-2665` |
| 钣金展开 / 折弯 / K 因子 | **library-only**（`aether_assembly::sheetmetal*`） | **library-only**；`/api/export/dxf` 恒 501；DSL `unfold_dxf` 显式拒绝 | 有按钮但**常失败**（`.DXF`） | 钣金工作区（P2，先接线）；当前按钮必须禁用或改文案 | [CAPABILITY_SCOPE.md:114](../../CAPABILITY_SCOPE.md)；`aether-mcp/src/tools.rs:3743-3747`；`aether-assembly/src/sheetmetal.rs:31-161` |
| 缝合（sew） | kernel trait 有 `sew_solid`，**无 HTTP/MCP 入口** | **library-only**（not_covered §5.9） | 无 | P2 | `contracts/lib.rs:844`；[PHASE16_REPORT.md:160](../../PHASE16_REPORT.md) |

### 4.4 导入 / 导出（Delivery）

| 能力 | 后端入口 | 诚实状态 | 现在 UI | 建议 UI 落点 | 证据 |
|---|---|---|---|---|---|
| STEP 导入（OCCT 权威读） | `/api/import/stp\|step` | **live**（OCCT 构建）；非 OCCT 构建**显式拒绝**（NIST 实测负例） | 无 | 文件菜单：Open STEP + 激活/仅导入选项 | `tools.rs:1453-1602` |
| DXF 导入（→ 草图 profile） | `/api/import/dxf` | **live（degraded）**：只回 profile 摘要，**不回坐标** → 不能直接建模；Z 投影/弦高降级会声明 | 无 | P1：导入对话框 + "无法直接拉伸"说明；后端补坐标（§5） | `tools.rs:1785-1898,1733-1778` |
| IGES 导入（→ 曲线 profile） | `/api/import/igs\|iges` | **live（degraded）**：type 126 不转换、控制多边形 bbox、可能无平面 profile | 无 | 同上 | `tools.rs:1903-2042` |
| STEP/AP242 导出 | `/api/export/stp` | **live**（`schema` 实测回读） | 有（`.STP` 按钮） | 导出对话框：schema 实测值/PMI/revision；文件名可编辑（现在固定 `AetherPart`） | `server.rs:262-330`；`tools.rs:3913-3928`；`cadStore.ts:629-632` |
| STL 导出 | `/api/export/stl` | **live** | **无按钮** | 导出对话框 | `server.rs:267` |
| IGES 导出 | `/api/export/igs` | **refused on OCCT-owned / live on analytic** | 有按钮（471 句柄后 501） | 动态可用性 + 原因 tooltip | `tools.rs:3869-3885` |
| HLR SVG / DXF | `/api/export/hlr_svg\|hlr_dxf` | 同上 | `.SVG` 有；hlr_dxf 无 | 图纸/导出对话框 | `server.rs:265-266` |
| 3MF 导出 | **无路由**，仅 MCP bundle `three_mf_base64` | **live via /api/mcp** | 无 | 导出对话框（走 MCP 或新增路由） | `tools.rs:3943` |
| 顶层装配 STEP（`NEXT_ASSEMBLY_USAGE_OCCURRENCE`） | 仅 CLI `--build-chassis\|turbofan\|porsche911` | **library-only/CLI-only**；产品 HTTP 不可达 | 无 | P1：示例工程生成（后台任务）或明示"CLI 能力" | `aether-kernel/src/step_io.rs:1035-1037`；`main.rs:80-223` |
| 3DXML / Parasolid / JT / OBJ | — | **absent** | 无 | 不要做按钮 | 全仓无实现（`grep 3dxml` 只命中注释/3MF 近似） |

### 4.5 装配 / BOM / 干涉 / 机构

| 能力 | 后端入口 | 诚实状态 | 现在 UI | 建议 UI 落点 | 证据 |
|---|---|---|---|---|---|
| 装配 DSL（`part`/`mate`） | 无产品入口；`build_assembly` 库级 | **library-only**；`/api/evaluate` **显式拒绝** | 无 | P1：后端接 `evaluate_assembly_inputs` + 新路由，UI 出装配树 | `evaluator.rs:134-161`；`aether-assembly/src/assembly.rs:272` |
| BOM（含 material/density/mass 列） | `AssemblyGraph::generate_bom`（库） | **library-only** | 无 | BOM 面板 | `aether-assembly/src/mates.rs:135-155,812` |
| 装配约束求解（mate 残差/DOF） | `solve_mates` / `MateSolveReport`（库） | **library-only**（CLI 三个 builder 用到） | 无 | 装配面板 | `mates.rs:186-215,248`；`main.rs:96-123` |
| 干涉 / 最小间隙（精确三角网格） | `interference_report`（库） | **library-only**（仅 crate 测试调用） | 无 | 装配面板 | `aether-assembly/src/interference.rs:1193-1235` |
| DOF 求解 / 装配树 | `dof_solver` / `tree`（库） | **library-only**（仅 examples/tests） | 无 | 装配树 | `aether-assembly/src/dof_solver.rs`；`tree.rs` |
| 机构运动学（joint + crank-slider） | `/api/mcp` `aether_assemble_kinematic_joint`、`aether_simulate_mechanism_motion` | **degraded**：刚体盒来自**活跃实体 bbox**，不是真装配；M16 产品接线仍是旧硬编码（not_covered §5.3） | 无 | P2；必须标"bbox 理想化机构" | `tools.rs:3308-3454`；[PHASE16_REPORT.md:154](../../PHASE16_REPORT.md) |
| 管路 YBC 走线 | `routing_piping.rs`（库） | **library-only 且无调用点**（全仓无 `aether_assembly::routing_piping` 使用） | 无 | 不做 | `aether-assembly/src/routing_piping.rs` |

### 4.6 FEA / 拓扑优化 / 标准件 / 反编译 / 其它

| 能力 | 后端入口 | 诚实状态 | 现在 UI | 建议 UI 落点 | 证据 |
|---|---|---|---|---|---|
| 真 B-Rep 网格 FEA（四面体、线性静力） | **无产品通道（D-044）**；`aether-fea` **未链接进 app/mcp** | **library-only** | 无 | **不要做按钮**；若要，标"库级/非产品" | `docs/evidence/waves/LEAD_DECISIONS.md:228-234`；`crates/aether-fea/src/lib.rs:1-33`；`Cargo.toml:3-16` |
| "快速 FEA"（悬臂梁 bbox 体素六面体 PCG） | `/api/mcp` `aether_run_fast_fea_static` | **degraded**：明写"envelope idealisation, not a mesh of the B-Rep" | 无 | P2 分析面板，必须标 idealization | `tools.rs:3158-3250` |
| 拓扑优化 / Gyroid 晶格 | `/api/mcp` `aether_optimize_topology_sdf` | **degraded**：只是 bbox 内晶格，不是拓扑优化 | 无 | P2，名字必须叫"晶格填充"而非"拓扑优化" | `tools.rs:3251-3304` |
| 标准件搜索（29 行目录） | `/api/mcp` `aether_search_standard_parts` | **live（目录很小）**：ISO 4762/4032/7089/ISO 15，29 行 | 无 | 标准件面板 + `aether_code` 片段插入源码 | `catalog.rs:161-202`；`tools.rs:3458-3517` |
| 标准件库（63 行、参数化生成器、闭式体积） | `aether-standards`（库） | **library-only**（app/mcp 未依赖） | 无 | P1：接进产品或明示"目录 = 29 行" | `crates/aether-standards/src/lib.rs:1-64`；`tests/wp_i6_catalog.rs:31` |
| STEP 哑实体反编译 → 参数化 DSL | `/api/mcp` `aether_decompile_step_to_dsl`（输入是**活跃快照**，不是 STEP 文件） | **degraded**：真 AAG 识别 + 体积回验；`lossy`/`DuplicateParameter`/`Unverifiable` 显式；OCCT 边元数据有已知缺陷 | 无 | P1 "重建特征树"按钮，显示体积误差与 lossy | `tools.rs:3521-3614`；`aether-decompiler/src/honesty.rs:192-214` |
| 4 视图 VLM 检查单（PNG） | `/api/mcp` `aether_render_multiview_vlm_sheet` | **live**（无快照时 `allow_mock` 才给 mock，且标 `source:mock`） | **有但假/空**：live 模式恒定"not exposed" | 接 MCP 或保持"未提供"；**禁止 mock 冒充** | `tools.rs:2539-2596`；`cadStore.ts:596-604` |
| 3D Git（提交/可视化 diff） | `/api/mcp` `aether_git_commit_3d_snapshot`、`aether_git_visual_diff_branches` | **degraded**：工作区内存分支，不是真 Git；diff 基于快照体积/网格 | **有但假**：面板硬编码 `+4,200 mm³` | 接线 MCP 后重做，或删除面板 | `tools.rs:3995-4070`；`Git3DDiffView.tsx:15` |
| 构造动画（播放/速度） | `/api/mcp` `aether_play_constructive_animation` | **live（只是状态位）** | UI 自己做前端动画（不调后端） | 保留前端播放，标"UI playback" | `tools.rs:3970-3994`；`ConstructiveTimeline.tsx:13-33` |
| 点云 → B-spline 曲线/曲面拟合 | `/api/mcp` `aether_fit_nurbs_from_point_cloud` | **live**（返回残差） | 无 | P2 逆向面板 | `tools.rs:2930-3057` |
| 渲染（VLM CPU 渲染器 / GPU offscreen） | `aether-render`（VLM sheet、visual diff、player 已被 MCP 用；wgpu 仅 example） | **live via MCP（VLM）/ library-only（GPU）** | 无 | P2 | `crates/aether-render/src/{headless_vlm,visual_diff,constructive_player}.rs`；`Cargo.toml:5-8` |
| 进程内 mock 内核（确定性占位） | MCP `allow_mock:true` 分支 | **degraded（source:mock + reason）** | 有 mock 模式 UI | 保留 mock 模式，但所有数值必须带 `MOCK DATA` 徽标 | `aether-mcp/src/honesty.rs:58-70`；`MockDataBadge.tsx` |

### 4.7 CLI 能力（`aether-app` 二进制，非 HTTP）

| CLI 路径 | 能力 | 诚实状态 | 是否值得暴露到 GUI | 证据 |
|---|---|---|---|---|
| `--serve [port] [--ui] [--open]` | 启动 HTTP + 内嵌 UI + 开无地址栏窗口 | **live**（产品唯一 GUI 入口） | 是（当前形态） | `main.rs:225-281` |
| `--mcp-stdio` | 标准 MCP stdio 服务（29 工具） | **live**（CLI） | 不必（GUI 走 `/api/mcp`） | `main.rs:71-78`；`aether-mcp/src/server.rs:94-112` |
| `--build-chassis` / `--build-turbofan` / `--build-porsche911` | 82 个唯一 STEP AP242 零件 + 统一装配 STEP + mate 收敛 + 干涉/间隙扫掠 + 位姿审计；**任一件不水密即退出码 1** | **live（CLI）**；HTTP 不可达 | **值得**：P1 "示例工程/装配样例"入口（作为后台任务，不能阻塞 UI） | `main.rs:80-223`；`crates/aether-app/src/chassis.rs`、`turbofan_engine.rs`、`porsche911.rs`；`pose_export.rs` |
| 默认（无参数） | 跑一个 smoke demo 并打印状态 | **live（demo）** | 否 | `main.rs:284-313` |

---

## 5. ④ UI 需要的后端补齐清单

> 优先级定义：**P0** = 工业软件"看起来能用"的最低门槛，缺了就只能叫 demo；**P1** = 主要工作流完整；**P2** = 加分项/实验性。
> 类型：**[新路由]** 新增 HTTP 端点；**[扩展]** 现有路由加字段（向后兼容）；**[前端]** 前端用已有数据自行推导，不改后端。

### 5.1 P0（10 项）

| # | 缺口 | 用户可见痛点 | 建议方案 | 类型 | 证据 |
|---|---|---|---|---|---|
| P0-1 | **完整语义选择器查询**：HTTP 只能 `feature_name`，谓词写不进请求 | 不能"选所有 +Z 面/所有凹边/半径 5 的圆柱面"→ 后续圆角/抽壳/测量都做不了 | `POST /api/select`：body = `SemanticSelectorContract`（或 DSL 子集文本），返回 `{matched_ids, domain, faces[]/edges[] 元数据, matched_count}`；直接复用 `kernel.query_selector` | **[新路由]** | `aether-mcp/src/tools.rs:2339-2376`；`contracts/lib.rs:1011`；`contracts/lib.rs:110-160` |
| P0-2 | **几何测量（面/边/点组合）** | 没有距离/角度/半径测量就不是 CAD | `POST /api/measure`：`{kind:"distance\|angle\|radius", a:{face:N\|edge:N\|point:[x,y,z]}, b:…}` → `{value_mm or deg, method, accuracy, note}`。面-面距离需 kernel 新增 trait 能力（或用 face/edge 元数据 + 采样，标注方法） | **[新路由]** + kernel 能力 | `contracts/lib.rs:748-1145`（无测量 fn）；`tools.rs:2377-2408`（仅点对点） |
| P0-3 | **结构化诊断**：422 只给一条字符串（`Syntax error at L:C` 格式可读但不可机读） | 无法在编辑器精确标红/跳转到出错行，无法区分语法/语义/内核失败 | `POST /api/evaluate` 422 body 增 `diagnostics:[{kind:"syntax\|semantic\|kernel", line, col, snippet, suggestion, message}]`；同时保留 `error` 字符串 | **[扩展]** | `parser.rs:14-31`（已有结构化字段，被 `to_string()` 丢掉）；`tools.rs:2136`；`server.rs:79-91` |
| P0-4 | **异步评估 + 进度 + 取消**：`/api/evaluate` 同步阻塞，无进度/超时/取消；OCCT 真实零件 83–177 s（R 类缺陷） | UI 会"假死"，用户只能等或杀进程 | `POST /api/evaluate`（带 `async:true`）→ `{job_id}`；`GET /api/jobs/{id}` → `{state:queued\|running\|done\|failed, progress:{feature_index,total,feature_name}, elapsed_ms, cancel:bool}`；`DELETE /api/jobs/{id}` 取消 | **[新路由]** | `server.rs:48-163`（全同步）；`aether-app/tests` 无进度断言；[PHASE16_REPORT.md:153](../../PHASE16_REPORT.md)（R02/R03 产品端未接线） |
| P0-5 | **能力/降级清单端点**：UI 无法知道"现在这个句柄能导哪些格式、哪些通道已降级、FEA 是否存在" | 只能靠硬编码或试错 → 必然出现"点了才 501"的假按钮 | `GET /api/capabilities` → `{build:{default:"occt",features:[…]}, handle:{owner:"analytic\|occt", export_channels:{stp:true, igs:bool, hlr_svg:bool, drawing_dxf:bool, sheetmetal_dxf:false, stl:true, three_mf:false}, reasons:{…}}, limits:{…}, source:"实测/静态声明"}` | **[新路由]** | `server.rs:44-47`（health 只有 2 字段）；`tools.rs:3743-3747,3869-3885` |
| P0-6 | **导入 profile 的坐标**：DXF/IGES 只回面积/计数/bbox，`extrusion_profiles` 只有顶点**计数** | 导入后无法直接拉伸建模 → 导入成了"看个摘要" | `POST /api/import/dxf\|igs` 响应增 `loops[].points_mm:[[x,y],…]`（或 `profiles[].outer/holes` 坐标）；可选 `POST /api/profile/extrude` 直接把导入 profile 变成 `extrude` 步骤 | **[扩展]** / [新路由] | `tools.rs:1733-1778`（无坐标）；`tools.rs:1753-1762` |
| P0-7 | **特征树 / 步骤游标同步**：UI 时间线是纯前端，后端 `active_step_index` 不被通知；DFM/剖面/VLM/rollback 都看后端游标 | UI 选第 2 步，DFM 却审计最后一步 → 结果对不上 | `PUT /api/step/{i}`（或复用 `aether_rollback_to_feature`）→ `{active_step_index, feature_name, step_count}`；`/api/evaluate` 响应已含每步 `feature_name/op_kind/source_span`，前端可先渲染树 | **[新路由]**（薄封装） | `tools.rs:2291-2335,775-791`；`cadStore.ts:384-387`（未调后端） |
| P0-8 | **质量属性产品化**：单实体质量/惯量只有 MCP；`/api/evaluate` 快照里有字段但无"当前实体"入口；analytic 后端惯量 null | 属性面板做不出来/会显示假 0 | 前端可从 `snapshots[active]` 读 volume/surface_area/centroid/bbox/mass/inertia（**已有**）；若需"任意句柄/导入实体"再调 MCP `aether_mass_properties` | **[前端]**（+ 可选 P1 路由） | `contracts/lib.rs:586-690`；`tools.rs:2409-2516` |
| P0-9 | **存档/撤销（Undo/Redo）** | 工业软件没有撤销=不可用 | 前端维护 source 快照栈 + evaluate 结果栈即可（后端无状态）；**不建议**后端做 undo | **[前端]** | `cadStore.ts`（无 history 字段）；01 报告 §1.4 |
| P0-10 | **导出结果回执 + 正确 kind**：`.DXF` 打错通道恒 501；导出无成功/失败回执 | 用户点导出不知道成没成 | 前端：`.DXF` 改调 `drawing_dxf`（或先 `drawing/summary`）；导出按钮按 `GET /api/capabilities` 动态禁用；导出成功显示 bytes + schema + 通道 | **[前端]** + P0-5 | `server.rs:256-268`；`backendClient.ts:29`；`App.tsx:178-183` |

### 5.2 P1（工作流完整）

| # | 缺口 | 方案 | 类型 | 证据 |
|---|---|---|---|---|
| P1-1 | 装配/BOM/干涉/DOF 无产品入口 | 新增 `POST /api/assembly/build`（`part/mate` 源码 → `AssemblyBuild`：parts/BOM/mates/干涉/DOF）并把 `build_assembly` 从具体 kernel 改为 trait；UI 出装配树 + BOM + 干涉面板 | **[新路由]** | `evaluator.rs:134-161`；`aether-assembly/src/assembly.rs:272`；`mates.rs:186-215` |
| P1-2 | 钣金展开 library-only；`.DXF` 通道恒空 | `POST /api/sheetmetal/unfold`（板厚/折弯/K → 展开 DXF）或把 `sheetmetal_dxf` 真正填进 bundle；DSL `sheetmetal_flange` 仍拒 | **[新路由]** | `aether-assembly/src/sheetmetal.rs:31-161`；`tools.rs:3743-3747` |
| P1-3 | 标准件目录太小（29 行）；`aether-standards` 63 行未接 | 把 `aether-standards` 加进 `aether-mcp` 依赖，`GET /api/standard-parts?query=` 或扩展 MCP 工具；UI 标准件浏览器 + 插入 DSL | **[扩展]** / [新路由] | `catalog.rs:9-202`；`aether-standards/src/lib.rs:1-64` |
| P1-4 | 图纸工作区（预览/剖视/局部放大/标题栏）只有后端 DXF/SVG | 后端够用；前端需要预览（SVG 可直渲染）+ `drawing/summary` 表格 + 未匹配告警 | **[前端]** | `server.rs:378-419`；`hlr_drafting.rs:452-527,664-704` |
| P1-5 | 精确剖面/连续性/曲率/Zebra 只对 analytic 句柄可用 | 后端：OCCT-owned 句柄提供网格级近似剖面（**必须标 APPROXIMATE**）或保持 501；前端按 `capabilities` 禁用 | **[新路由]**（可选）/ 保持 refused | `tools.rs:3869-3885`；`wp_k5_default_occt.rs:256-300` |
| P1-6 | 多体不导出/不合并 | 前端显示聚合状态；后端支持 `boolean_union` 提示（已有 DSL 路径） | **[前端]** | `server.rs:92-101`；`tools.rs:2220-2232` |
| P1-7 | 3D Git 面板是假数据 | 接 `aether_git_commit_3d_snapshot`/`aether_git_visual_diff_branches`（或删面板） | **[前端]** + 现有 MCP | `tools.rs:3995-4070` |
| P1-8 | 装配样例（82 件）只在 CLI | 后台任务式 `POST /api/samples/{chassis\|turbofan\|porsche911}`（复用 CLI builder，返回 manifest） | **[新路由]** | `main.rs:80-223` |

### 5.3 P2（实验/加分）

| # | 缺口 | 方案 | 类型 | 证据 |
|---|---|---|---|---|
| P2-1 | 反向工程（点云拟合 / 反编译） | 已有 MCP，前端加"逆向"实验面板 | **[前端]** | `tools.rs:2930-3057,3521-3614` |
| P2-2 | "快速 FEA"/晶格填充 | 已有 MCP，但必须标"包络理想化/晶格填充"，不得写 FEA/拓扑优化 | **[前端]** | `tools.rs:3158-3304`；D-044 |
| P2-3 | 装配机构运动（bbox 刚体） | 已有 MCP，标"bbox 理想化机构" | **[前端]** | `tools.rs:3308-3454`；[PHASE16_REPORT.md:154](../../PHASE16_REPORT.md) |
| P2-4 | 4 视图 VLM 检查单 | 走 MCP 取 PNG；保留 `source:mock` 标注 | **[前端]** | `tools.rs:2539-2596` |
| P2-5 | 真 FEA（aether-fea） | **不接**（D-044：无产品通道，且仅线性小变形静力）；若未来接，必须新增 crate 依赖 + 产品 WP | — | D-044 |
| P2-6 | 3DXML/Parasolid 等格式 | 无实现，不做按钮 | — | 全仓无实现 |

### 5.4 最终必须新增的后端接口（≤5，供决策层拍板）

| 序 | 端点 | 覆盖的 P0 | 理由 |
|---|---|---|---|
| 1 | `POST /api/select` | P0-1 | 选择模型是 CAD 的"第一公民"，现在被削成 feature_name |
| 2 | `POST /api/measure` | P0-2 | 测量/检查/DFM 前置都依赖它 |
| 3 | `GET /api/capabilities` | P0-5/P0-10/P1-5 | 让 UI 的"诚实映射"可编程，而不是靠硬编码红名单 |
| 4 | `POST /api/evaluate` 异步化（`POST /api/jobs` + `GET /api/jobs/{id}` + `DELETE`） | P0-4 | OCCT 慢特征（83–177 s）下同步阻塞必然假死；也是进度条/取消的唯一合法来源 |
| 5 | `POST /api/quality`（DFM + 公差检验计划 + 最坏间隙聚合） | §4.3 制造/公差面板（DFM 现在只在 `/api/mcp`） | 现在散在 `/api/mcp`，产品化后 UI 有稳定 typed 契约；同时把 `GET /api/tolerance` 并入 |

> 其余（结构化诊断、导入坐标、步骤游标、装配/钣金/标准件/样例）可先走 **[扩展]/[前端]** 或复用 `/api/mcp`，不占"新增路由"名额。

---

## 6. ⑤ 诚实性红线清单（必须带"降级/未覆盖/实验性"标注）

> 依据顺序：项目既有口径（Gate-S 四态 / not_covered / D-044 / CAPABILITY_SCOPE S1–S8）→ 内核 payload 里的显式字段 → 现有 UI 的假数据。

### 6.1 项目既有口径（UI 文案的"唯一合法来源"）

| 口径 | 内容 | 对 UI 的要求 | 证据 |
|---|---|---|---|
| **Gate-S 四态** | PASS（行为正确）/ REFUSED（显式拒绝）/ **LIE（返回成功但错）** / UNKNOWN（超时/崩溃/不可判定，按不通过计） | UI 不得把 "Gate-S = PASS" 说成"全部正确"；"refused"要显示为"不支持（已说明原因）"而非错误 | `docs/evidence/plan_audit/GATE_S_SPEC.md:57-60,75` |
| **硬门口径** | 产品默认构建 **S 类 lie = 0 → 硬门 PASS**；解析构建仍有 **2 条** S 残余；**产品默认仍有 15 条非 S 类 lie** | 状态栏/关于对话框必须分别写"产品默认 S 类硬门通过"与"非 S 类已知缺口 15 条" | `docs/PHASE16_REPORT.md:19,98-112,143,172` |
| **not_covered（21 项）** | 含：解析残余、请求级预算未接线、M16 装配未接线、M17 六通道、M20 圆盘多孔族、M25 轴承包络、圆角估计器、S09 自愈、**FEA 无产品通道**、钣金单折弯、钣金仅库 API、NURBS 边界、容差记账不可得、螺纹/变位齿轮体积 not_covered、S8 未解禁、Gate-S 覆盖 60/63 | UI 的"能力"页/按钮 tooltip 必须能逐条引用这些边界 | `docs/PHASE16_REPORT.md:150-172` |
| **D-044** | WP-I9 FEA 不追加产品接线；**FEA 为库级能力、无产品通道** | **禁止**出现 FEA 按钮/菜单；任何"应力分析"入口都不得以 aether-fea 名义出现 | `docs/evidence/waves/LEAD_DECISIONS.md:228-234` |
| **S1–S8 解禁台账** | S1 NURBS 进行中（Gate-S 语料未装）；S2 钣金"已解禁（限定：仅单直折弯 + library API）"；S3 齿轮/螺纹"已解禁（限定）"且螺纹/变位齿轮体积 not_covered；S4 FEA"已解禁（库级）"；S5 装配/DOF"已解禁（crate 层，产品未接线）"；S6 离线自包含（非安装包）；S7 标准件"已解禁（63 件，但产品目录只 29 行）"；S8 **未解禁**（0.03% 级偏差仍在） | UI 能力页按 S1–S8 逐行显示"限定/未解禁"，不得写"全支持" | `docs/CAPABILITY_SCOPE.md:111-121` |
| **三构建语义** | 产品默认=`occt`；analytic=`--no-default-features`；occt crate 套件=`--features occt`；能力数字不得混用 | 关于/诊断面板写清当前构建 | `docs/CAPABILITY_SCOPE.md:23-25`；`crates/aether-app/Cargo.toml:12-23` |
| **多体语义（D-046）** | 多 root → 聚合快照 `degraded:true`，单句柄≠compound | 特征树/状态栏显示多体聚合，导出按钮要提示"仅最后一个 body" | `server.rs:92-101`；`tools.rs:2206-2232` |
| **空结果/零间隙口径** | 空交集/零间隙相切/被吃光 → **显式错误**，不是 0 体积实体 | UI 显示"求交无实体（原因）"，不得显示体积 0 的"成功" | `docs/CAPABILITY_SCOPE.md:85-98` |

### 6.2 现有 UI：必须立刻处理的假按钮/假指标

| ID | UI 元素 | 现状（证据） | 风险 | 必须的处理 |
|---|---|---|---|---|
| H1 | **3D Git Diff 面板** | 硬编码 `+ Added Rib: +4,200 mm³`（`Git3DDiffView.tsx:15`），非 mock 也显示 | 伪造工程数值（Gate-S LIE 级问题） | **删除或接真数据**（`/api/mcp` `aether_git_*`）；未接前禁止展示任何体积数字 |
| H2 | **`Class-A Zebra`** | 只是 `wireframe:true` + 高 metalness（`Viewport3D.tsx:196-205`） | 冒充 Class-A 检查 | 改名"线框"；或接 `aether_render_zebra_and_curvature` 的**曲率数值**并注明"斑马渲染不提供"（`tools.rs:2914-2918`） |
| H3 | **`2D Sketch`** | 只把相机切俯视 + 禁 orbit（`Viewport3D.tsx:127-133`） | 让用户以为能画草图 | 标"实验性/仅顶视"；真草图要先补后端（§3.5 限制） |
| H4 | **`Cut Z` 滑块** | three.js 客户端 `clippingPlanes`（`Viewport3D.tsx:178`） | 冒充精确剖面 | 改名"可视裁剪（近似）"；精确剖面走 MCP 并在图上标 analytic 前置 |
| H5 | **`.DXF` 导出按钮** | 打到 `sheetmetal_dxf` 通道，bundle 恒 `null` → **501**（`server.rs:264`；`tools.rs:3941`） | 常态失败按钮 | 改调 `drawing_dxf`（需 `@param` 尺寸源）或先 `drawing/summary`；无前置时禁用并给原因 |
| H6 | **`.IGS` / `.SVG` 导出** | 仅 analytic-owned 句柄可用；OCCT-owned → **501**（`tools.rs:3869-3885`） | 时好时坏的无解释失败 | 按 `capabilities.handle.owner` 动态禁用 + tooltip 原因 |
| H7 | **`4-View VLM Audit`** | live 模式恒返回"not exposed"文本（`cadStore.ts:596-604`） | 空按钮 | 未接线前禁用；接线后若用 mock 必须 `source:mock` 徽标 |
| H8 | **时间线增删改** | `addFeature/updateFeature/removeFeature` 只改前端数组，不重算（`cadStore.ts:343-382`） | 假编辑：用户以为几何变了 | 禁用或改成"写源码 + evaluate"事务；未实现前只读 |
| H9 | **时间线播放** | 前端 `setInterval(40ms)`（`ConstructiveTimeline.tsx:13-33`），未调后端 playback | 可接受但被误认为后端 4D | 标"UI 播放"；后端 `aether_play_constructive_animation` 只是状态位（`tools.rs:3970-3994`） |
| H10 | **参数滑块范围** | `UiParameterContract` 无 `min_declared/max_declared`；UI 用 min/max 硬夹取（`AutoParamPanel.tsx:53-60`；`params.ts:31-38`） | 合成提示值被当成规格边界（S08 明确"不是硬边界"，`ast.rs:30-38`） | 后端 `to_ui_parameters` 增 `min_declared/max_declared`；UI 对合成范围标"滑杆范围（非规格）" |
| H11 | **质量/惯量面板（待做）** | `mass_property_accuracy`/`density_source`/`inertia_unavailable_reason` 都在契约里（`contracts/lib.rs:606-645`） | 容易显示假 0 惯量 | 显示 `density_source`（assumed_default=7850 假设）；`inertia=null` 时写"不可用（原因）" |
| H12 | **多体状态** | 快照/评估带 `degraded:true` + reason（`server.rs:92-101`） | 用户不知道自己在看聚合体 | 状态栏徽标"多体聚合（degraded）" + 原因 |
| H13 | **自愈徽标** | `healing_warning` 有 requested/fallback/reason（`Timeline` 只显示"Self-Healed"） | 隐藏了"降级"事实 | 显示 requested→fallback + reason；`fillet_checks.status=unverifiable` 显示"圆角不可核验（UNKNOWN）" |
| H14 | **网格降级** | `/api/evaluate` 自动省略网格时回 `mesh_included:false` + reason（`server.rs:126-152`） | 用户看到空视口不知为何 | 状态栏/视口提示"网格走二进制端点"；viewport 已有 fallback 提示可复用（`Viewport3D.tsx:460-468`） |
| H15 | **导出 schema** | 请求 `use_ap242:true` ≠ 文件实际 schema；响应 `schema` 是 `FILE_SCHEMA` 实测（`tools.rs:3913-3928`） | UI 硬写 "AP242" 可能说谎 | 导出回执显示实测 schema（`schema`/`schema_error`） |
| H16 | **Health 徽标** | `{"status":"ok","kernel":"AETHER-KERNEL-L6"}`（`server.rs:44-47`） | "LIVE KERNEL" 不说明后端/构建 | 扩 health 或新增 capabilities，显示 `occt/analytic`、版本、能力清单 |
| H17 | **锚点 = AI 输入** | anchor 是纯数据（`server.rs:179-235`），`inferred_semantic_selector` 是前端字符串（`semanticSelector.ts:10-30`），后端不编译/不执行 | 用户以为锚点能驱动重建 | 标"仅记录语义选区，不驱动重建"；真驱动需 `POST /api/select` |
| H18 | **`4D Replay`/`Growth`** | 客户端插值（`Viewport3D.tsx:180-210`、`ConstructiveTimeline`） | 与后端快照无强关联 | 标"基于快照的 UI 动画"即可（可接受） |

### 6.3 必须带上"降级/未覆盖/实验性"徽标的能力（后端已声明，UI 不得擦掉）

| 能力 | 后端已有标记 | UI 必须显示 | 证据 |
|---|---|---|---|
| 螺纹体积、变位齿轮体积 | `not_covered`（台账） | "体积口径未覆盖" | [CAPABILITY_SCOPE.md:115](../../CAPABILITY_SCOPE.md) |
| 齿轮/螺纹/螺旋 | 限定范围（斜齿/内齿/齿条/修形不在范围） | "限定：标准渐开线" | 同上 |
| 钣金 | 仅单直折弯 + library API | "库级/单折弯" | [CAPABILITY_SCOPE.md:114](../../CAPABILITY_SCOPE.md) |
| FEA | D-044 无产品通道 | 不出现 FEA 入口 | D-044 |
| 快速 FEA / 晶格 | `idealization` 文本 + "不是拓扑优化" | "包络理想化"/"晶格填充" | `tools.rs:3225,3283-3300` |
| 机构运动 | bbox 派生刚体；M16 未接线 | "bbox 理想化机构" | `tools.rs:3323-3337`；[PHASE16_REPORT.md:154](../../PHASE16_REPORT.md) |
| NURBS | S1 进行中；周期/裁剪/多片拼接不在范围 | "实验性/限定" | [CAPABILITY_SCOPE.md:113](../../CAPABILITY_SCOPE.md) |
| 曲面连续性 | G3 不评估 | "G3 未评估" | `tools.rs:252-254`（工具描述） |
| 斑马 | `zebra.rasterized=false` | "不提供斑马渲染" | `tools.rs:2914-2918` |
| 图纸尺寸 | 未匹配 → 409；残差必须≈0 | 残差表 + 未匹配列表 | `server.rs:399-416,942-950` |
| STEP 导入 | 非 OCCT 构型显式拒绝（NIST −0.083%/+19.8% 负例） | 构建不符时禁用 | `tools.rs:1469-1480` |
| DXF/IGES 导入 | `degraded_reason`（Z 投影/type126 未转换/bbox 含控制多边形） | 显示降级原因 | `tools.rs:1811-1827,1919-1945` |
| 反编译 | `lossy` + `degraded_reason` + 体积误差 | 显示误差与 lossy | `tools.rs:3576-3602` |
| 多体 | `degraded:true` | 显示聚合 | `server.rs:92-101` |
| analytic 构建 | 2 条 S 类残余、Gate-S 覆盖按构建分开 | 构建徽标 + "解析模式残余" | [PHASE16_REPORT.md:112](../../PHASE16_REPORT.md) |
| S8 | 未解禁（0.03% 级偏差） | 精度声明 | [CAPABILITY_SCOPE.md:120](../../CAPABILITY_SCOPE.md) |

---

### 6.4 调研中新发现的内核诚实缺口（建议立项，不属既有台账）

| ID | 缺口 | 静态证据 | 影响 | 建议 |
|---|---|---|---|---|
| N1 | **中间特征体被静默丢弃**：只有 `pipeline_finals`（每条 `let` 的**最后一个**句柄）会进入多体聚合；算子忽略上游 `cur_handle` 时（基本体/sweep/nurbs/gear/helix/thread/loft），上游句柄既不在 `consumed_handles` 也不在 `pipeline_finals` → 不进入多体聚合，也不报错 | `evaluator.rs:387-397`（只把命名实参记入 consumed）、`:500-511`（只把 pipeline 最后一个句柄记为 final）、`:619-625`（aggregate 的 roots 只取 `pipeline_finals` 且过滤 consumed） | `let b = box(100mm×80mm×50mm) \|> sphere(...);` 时间线显示 2 步、最终实体只有 sphere，box 的 400,000 mm³ 几何被**静默从最终结果里丢掉**（与 S11/D-046 的"多体不静默丢弃"承诺不一致）。**本报告为静态推断，未实测**，建议先写 Gate-S case 验证 | 加 Gate-S case + 修求值器：非 final 且未消费的中间句柄也要么报错，要么并入多体聚合 |
| N2 | **MCP `resources` / `prompts` 只声明不实现**：`resources/list`、`prompts/list` 有返回，但全仓无 `resources/read` / `prompts/get` 处理分支 | `aether-mcp/src/server.rs:57-70`；全仓 grep 无 `resources/read`/`prompts/get` | 声明了 3 资源 + 3 提示，客户端读取会 `-32601` | 要么实现 read/get，要么把 `resources`/`prompts` capability 置 false（诚实优先） |
| N3 | **服务端 `active_step_index` 与 UI 时间线游标不同步**：`/api/evaluate` 每次把服务端游标设为最后一步（`tools.rs:2182`），而 UI 时间线任意切步不通知后端（`cadStore.ts:384-387`，见 §5 P0-7） | `tools.rs:2182`；`cadStore.ts:384-387` | 服务端工具（DFM/剖面/VLM/rollback）与用户所见步骤不一致 | 见 P0-7 薄路由 |
| N4 | **`UiParameterContract.mutability_kind` 恒为 `SingleParamRef`**：`to_ui_parameters` 把全部参数硬编码成 `SingleParamRef`，`Expr::mutability_kind()` 的真正分类（DirectLiteral/CompoundExpression）没被用 | `aether-lang/src/ast.rs:255-283` | UI 无法知道"这个参数是复合表达式，改字面量可能改不到真实驱动值" | `to_ui_parameters` 用真实 `mutability_kind`；UI 对 `CompoundExpression` 标"复合表达式" |
| N5 | **`/api/evaluate` 无法设置密度**：HTTP 层只转发 `source_code`（`:64-72`），`density_kg_m3` 只在 MCP `aether_apply_code_patch` 与 `/api/scan` 上可用 | `server.rs:64-72`；`tools.rs:2093-2124` | UI 的材质输入无法通过主求值通道生效，只能再走 `/api/mcp` | 扩展 `/api/evaluate` 请求增 `density_kg_m3`（可选，语义同 MCP：null=重置默认） |

---

## 7. 附录

### 7.1 证据索引（本报告引用的关键文件）

| 文件 | 内容 |
|---|---|
| `crates/aether-app/src/server.rs` | 14 条 API match 分支（13 类能力）、CORS/HEAD/limits、二进制包、drawing/import/export 细节 |
| `crates/aether-app/src/ui.rs` | 内嵌 UI 静态托管 / HEAD / 别名 |
| `crates/aether-app/src/commands.rs` | 64 B 二进制头 + 数组布局 |
| `crates/aether-app/src/main.rs` | CLI：--serve/--mcp-stdio/--build-* |
| `crates/aether-mcp/src/tools.rs` | 29 工具实现 + `list_mcp_tools` 官方描述 |
| `crates/aether-mcp/src/server.rs` | JSON-RPC 方法/资源/提示（无 read/get） |
| `crates/aether-mcp/src/honesty.rs` | `tool_ok/tool_mock/tool_unsupported` 三态信封 |
| `crates/aether-mcp/src/design_table.rs` | 设计表/范围扫描 |
| `crates/aether-mcp/src/catalog.rs` | 29 行标准件目录 |
| `crates/aether-lang/src/{parser,evaluator,ast,lexer,tolerance}.rs` | DSL 语法/算子/选择器/草图/公差 |
| `crates/aether-contracts/src/lib.rs` | 选择器/快照/元数据/锚点/kernel trait（无测量） |
| `crates/aether-kernel/src/hlr_drafting.rs` | 图纸/HLR/剖面/尺寸匹配 |
| `crates/aether-kernel/src/{step_io,iges_io,mesh_3mf_stl,dxf_import,iges_import}.rs` | 格式读写 |
| `crates/aether-assembly/src/{assembly,mates,interference,dfm,tolerance,sheetmetal*,dof_solver,tree,kinematics,fea_lite}.rs` | 装配/BOM/干涉/DFM/公差/钣金 |
| `crates/aether-standards/src/lib.rs` | 63 行标准件库（library-only） |
| `crates/aether-fea/src/lib.rs` | 库级 FEA（D-044） |
| `crates/aether-decompiler/src/{recognizer,honesty}.rs` | AAG 反编译 + 体积回验 |
| `apps/workbench-ui/src/{App.tsx,api/backendClient.ts,store/cadStore.ts,components/*}` | 现 UI 调用面与假指标 |
| `docs/CAPABILITY_SCOPE.md` / `docs/PHASE16_REPORT.md` / `docs/evidence/plan_audit/GATE_S_SPEC.md` / `docs/evidence/waves/LEAD_DECISIONS.md` | 既有诚实口径（S1–S8 / not_covered / Gate-S 四态 / D-044） |

### 7.2 本报告未覆盖 / 未验证（诚实边界）

1. **未运行程序**：本报告是静态源码阅读 + 已提交测试/报告的交叉核对，**没有**在本机起 `aether-app --serve` 做实测 HTTP 往返；所有 live/degraded/refused 判定都以代码分支 + 已提交测试断言为据（测试文件路径已给）。若需实测，见 7.3。
2. **UI bundle 新鲜度**：`apps/workbench-ui/dist/` 是 **force-tracked 预构建产物**（`docs/evidence/waves/WP-I5/REPORT.md:22-30`），源码改动后必须 `pnpm build` + 重钉 `prebuilt.integrity.sha256` 才会进入二进制；本文对"现在 UI"的判断基于 `src/**` 源码（与 01 报告一致），**未**反编译 `dist/index-*.js` 逐字符串比对。
3. **装配/钣金/FEA/标准件库的 library-only 判定**基于 `Cargo.toml` 依赖 + 全仓调用点 grep；未逐条跑它们的 crate 测试。
4. **OCCT 句柄归属的运行时比例未测**：只知道"analytic-first + OCCT-first 特征清单"（`crates/aether-kernel/src/auto_kernel.rs:3-26`），不知道真实模型里 analytic/OCCT 句柄占比；UI 必须按句柄查询（P0-5）而不是猜。
5. **Gate-S 数字以 `docs/PHASE16_REPORT.md` 收口版为准**（303 结果 / 产品默认 S-lie 0 / 15 条非 S lie / 21 项 not_covered）；未重新跑 Gate-S。
6. `resources/list`/`prompts/list` **只有声明没有读取路径**，是全仓 grep 结论（无 `resources/read`/`prompts/get` 匹配）；未验证 MCP 客户端会不会因此报错。

### 7.3 复现 / 复核命令

```bash
# 路由清单（14 条 API match 分支：13 类能力 + OPTIONS）
grep -n '("GET"\|("POST"\|("DELETE"\|("OPTIONS"' crates/aether-app/src/server.rs

# MCP 工具清单（29）
grep -n '^        "aether_' crates/aether-mcp/src/tools.rs

# 官方工具描述（可直接当 UI tooltip 素材）
grep -n 'name: "aether_' crates/aether-mcp/src/tools.rs

# DSL 算子清单
grep -n '^        "[a-z_]*"' crates/aether-lang/src/evaluator.rs | sed -n '1,40p'

# 导出通道与实际可用性
grep -n 'sheetmetal_dxf\|unavailable.insert\|hlr_svg\|drawing_dxf' crates/aether-mcp/src/tools.rs

# UI 假指标
grep -n '4,200\|wireframe: showZebraStripes\|sectionCutZ' apps/workbench-ui/src/components/*.tsx

# 库级判定（谁依赖谁）
grep -n 'aether-fea\|aether-standards\|aether-assembly' crates/aether-app/Cargo.toml crates/aether-mcp/Cargo.toml Cargo.toml

# 实测（需要真跑，本报告未做）
cargo build -p aether-app --release
target/release/aether-app(.exe) --serve 7878 &
curl -sS http://127.0.0.1:7878/api/health
curl -sS -X POST http://127.0.0.1:7878/api/evaluate -d '{"source_code":"let b = box(dx=20mm,dy=20mm,dz=10mm);"}'
curl -sS -X POST http://127.0.0.1:7878/api/export/dxf -d '{"part_name":"B"}' -i   # 预期 501（sheetmetal 通道）
curl -sS -X POST http://127.0.0.1:7878/api/export/drawing_dxf -d '{"part_name":"B"}' -i  # 预期 409（无 @param 尺寸源）
```

---

*本文件为只读调研产物；未修改任何代码、未 git commit。*
