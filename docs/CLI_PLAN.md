# AETHER-CAD · CLI-first 深度实施计划（W10）—— 去 WebUI / AI 原生操作面

> **实施状态（2026-12-12）**：W10.1 / W10.2 / W10.3 / W10.4 / W10.5 / W10.7 **已实施**（22 条命令、
> C1–C8 验收矩阵、T1–T10 = 9 PASS + 1 PARTIAL）；**W10.6（TUI）按 §11 Q4(a) 单独立项，本轮零代码**。
> 交付报告：`docs/evidence/waves/W10_CLI/REPORT.md`｜AI 闭环实录：`docs/evidence/waves/W10_CLI/AI_LOOP.md`
> 用户手册：`docs/CLI.md`｜命令面矩阵：`docs/cli_parity.json`（实测 86 静态 + 4 context = 90，
> 与本文件 §4.5/§9 的 76+4=80 存在**历史差异**，差异原因与计数规则见矩阵的 `plan_reference`/`counting_rule`）。
> 实施期的两条口径修正：① C1 的双路等价用 **1e-9 相对容差**（OCCT 实例间末位抖动，逐字节相等不可达且会变成假门禁）；
> ② `mcp-call` 对 `supported:false` 与产品命令统一为**拒绝（exit 3）**。

状态：**计划冻结稿（本轮只做计划，不写实现）** · 日期：2026-12-09 · 基线：master `47985ab`（W9 修复 + 门禁）
决策前提（已确认）：**采用 A 方案 = AI 原生 CLI（结构化 JSON）**；TUI 的 Rust 依赖已获批，但**本轮不实施**；
WebUI 不删除，降级为可选的人类视图；内核与 DSL 是唯一事实源，CLI 不得引入第二套数据模型。

---

## 1. 为什么做 / 做到什么算成功

### 1.1 动机（用户原话）

> 「我想不用 webui，可以做 CLI，但是能不能把 CLI 的界面做得跟现在的 Webui 界面一模一样，
> 因为 CLI 的话 AI 更好操控，就像嘉立创的 CLI。」

拆解成三条可验收的目标：

1. **AI 可操控**：AI 用确定性命令 + 结构化 JSON 完成建模/检查/交付，**不需要截图、不需要算像素坐标**。
   对照：W9 审查为了点一个按钮，需要 CDP、`:hover` 校验、物理像素换算、逐张读图；CLI 下这些成本归零。
2. **人去 WebUI 化**：不启动浏览器、不占用端口、不依赖 Node/Chrome，也能完成完整工作流。
3. **"界面一样"**：指**信息结构与命令语义**一致（同样的面板分区、树/检查器/时间线字段、同样的命令 id、
   同样的诚实状态词），不是像素级复刻。像素级/3D 实时渲染只在可选 TUI 的终端图形档位里近似实现（见 §8）。

### 1.2 非目标（明确不做）

- 不复制 GUI 的动画、阴影、macOS 视觉质感；不在 CLI 里做鼠标拖拽。
- 不删除 WebUI：`serve` 保持可用，作为人类视图与既有交付形态。
- 不改内核语义、不改 DSL 语法；CLI 只是新的**调用面**。
- 不做联网/云服务；不做多用户/远程会话。

### 1.3 成功判据（一句话）

> 在一台**没有 Node、没有浏览器、PATH 为空**的机器上，AI 只用 `aether-app <cmd> --json`
> 就能完成「建模 → 检查 → 交付 → 回读验证」全链路，且失败时拿到可自动修正的原因；
> 同一 DSL 经 CLI 与 WebUI/HTTP 两条路径得到**逐字段相同**的几何结果。

---

## 2. 现状盘点：可复用的地基（决定了本计划的成本）

| 资产 | 事实 | 复用方式 |
| --- | --- | --- |
| **`LiveAppBackend::dispatch_http(method, path, body) -> (u16, &'static str, Vec<u8>)`** | `crates/aether-app/src/server.rs:30` —— HTTP 服务器与全部测试都用它；壳层与内核的唯一接缝 | **CLI 直接进程内调用它**：无端口、无网络、与 UI/HTTP 语义逐字节一致 |
| **HTTP 路由族** | `/api/health`、`POST /api/evaluate`、`GET /api/snapshot/:i/binary`、`POST /api/export/{stp,step,igs,iges,dxf,hlr_dxf,hlr_svg,stl,drawing_dxf,drawing_svg}`、`POST /api/import/{stp,step,dxf,igs,iges}`、`POST /api/scan`、`POST /api/drawing/summary`、`GET/POST/DELETE /api/anchors`、`POST /api/mcp` | CLI 子命令 1:1 映射，不新造协议 |
| **29 个 MCP 工具** | `crates/aether-mcp/src/tools.rs`：`list_mcp_tools()` + `dispatch_mcp_tool(state, name, args)`（测量/质量/DFM/干涉/FEA/装配/标准件/反编译/导出/导入/自愈/动画/视觉 diff…） | `capabilities`（列清单）与 `mcp-call`（单次调用）直接复用；AI 可用同一套工具名 |
| **80 条 UI 命令目录** | `apps/workbench-ui/src/commands/catalog.ts`：76 条静态命令 + 4 条 `context.*` 选择态合成命令 | parity（§6）逐条映射；`context.*` 标注 `not_applicable` + 需显式选择参数的理由 |
| **离线交付验收范本** | `crates/aether-app/tests/wp_i5_offline_ui.rs`：空 PATH + 临时目录启动真实 exe | CLI 的离线测试照抄该模式 |
| **已有非 UI 入口** | `--mcp-stdio`（AI tool 传输）、`--build-chassis/--build-turbofan/--build-porsche911`（装配构建器） | 保留；`mcp-stdio` 变成子命令别名 |
| **离屏渲染** | `aether-render::gpu_offscreen::render_mesh_offscreen_png`、`headless_vlm::render_4quad_png` | 可选 TUI 的 3D 视口"真帧"档位（§8.3） |
| **测试/门禁基线** | UI 551/551、Rust 三构建 ALL_GATES=1（`docs/evidence/waves/W9/gates.summary`） | 每个 W10 WP 沿用「实现 + 独立审查 + 门禁 + 证据」流程 |

**结论**：Phase 1 的工程量集中在**契约（JSON/退出码）、参数解析、测试与文档**，
功能实现几乎全部是「把已有 `dispatch_http` 路由包一层」，**不需要新增任何 Rust 依赖**。
TUI 才需要新依赖（已获批，且 crates.io 可达：crossterm/ratatui 200，本机 registry 缓存中暂无 → 需 vendor，见 §8.5）。

---

## 3. 架构决策（ADR）

### D-CLI-1：子命令留在同一个二进制里
`aether-app <command> [options]`，同时保留全部旧 flag（`--serve/--ui/--open/--mcp-stdio/--build-*`）。
- 理由：交付形态是单 exe；`wp_i5_offline_ui`、桌面快捷方式、`apps/desktop-shell/` 全部不动。
- 额外：release 时附带同名副本 `aether.exe`（同一字节，argv[0] 不影响行为），让用户能 `aether eval ...`。
- 备选（不推荐）：新 `aether-cli` crate 产生第二个 exe —— 双二进制会让离线交付与测试矩阵翻倍。

### D-CLI-2：CLI 走进程内 dispatch，而不是回环 HTTP
- 好处：无端口冲突（不再需要 7878）、无网络栈、启动即用、与 UI 语义天然一致（同一函数）。
- `serve` 子命令保留 HTTP 模式（给 WebUI/外部客户端）；两者共用同一 backend 构造。
- 代价：CLI 每次进程一个新内核实例 → 冷启动成本需实测（§9 R2）；多命令流程用 `--script`（D-CLI-4）。

### D-CLI-3：JSON 契约 = 内核响应原样 + CLI 信封
- 信封只加 `ok/schema_version/command/status`，`data` 内是**未经改写**的内核响应（`snapshots/parameters/evaluation`）。
- 理由：AI 与既有测试都以内核 schema 为准；改写会造出第二套模型，违反"唯一事实源"。
- 例外：`steps`/`capabilities` 是投影视图（显式标注 `view: "projection"`），不改变 `eval` 的原始输出。

### D-CLI-4：状态模型分三档，按需演进
1. **一次性（Phase 1 默认）**：每个进程一个 backend，`eval` 即用即弃；
2. **批处理 `--script <file>`（Phase 5）**：一个进程内按序执行多条命令，共享内核状态（等价于 GUI 的一次会话）；
3. **会话目录 `--session-dir`（Phase 5，可选）**：把源文件/选择/参数落盘，跨进程续接；**不做常驻 daemon**。

### D-CLI-5：TUI 是独立 feature + 独立 crate，
`tui` feature 默认关闭；`crates/aether-app-tui` 依赖 `aether-app`（lib）+ `ratatui/crossterm`，
不进入 CLI 最小依赖图；不参与 AI 主路径。

### D-CLI-6：诚实性硬规则（与 S 类 register 对齐）
- 任何失败都必须：非零退出码 + `{"ok":false,...}` + **内核原因逐字透传**；
- 禁止：静默成功、假默认值、把"未接线"包装成成功、`--out` 失败却留下半截文件（先写临时文件再原子改名）；
- `--json` 模式下 stdout **只允许一个 JSON 文档**（或 `--out` 时的二进制），人类日志一律走 stderr。

---

## 4. 命令面规格

### 4.1 命名与通用参数

```
aether-app <command> [options]        # 所有命令共同支持：
  --json            输出信封 JSON（默认；见 §5.4 关于 compact）
  --compact         单行 JSON（给 AI / 管道）
  --pretty          pretty-print（给人）
  --file <path>     读 AetherScript 源文件
  --source "<dsl>"  直接给源（与 --file 互斥；`-` = stdin）
  --out <path>      二进制输出（export/snapshot 必需）
  -h/--help, -V/--version
```

### 4.2 Phase 1：读与算（无依赖，最小闭环）

| 命令 | 作用 | 关键实现（进程内） | 输出 `data` |
| --- | --- | --- | --- |
| `eval` | 求值 AetherScript | `POST /api/evaluate`（`--no-mesh` → `include_mesh:false`） | 内核原响应：`snapshots[] / parameters[] / evaluation / mesh_included` |
| `steps` | 求值后只列步骤（投影） | 同上 + 投影 | `{view:"projection", step_count, steps:[{index,feature,op_kind,volume_after_mm3,volume_delta_mm3,watertight,warning,mass_kg}], parameters}` |
| `snapshot` | 取某步二进制网格 | `GET /api/snapshot/{n}/binary` | `{step, bytes, sha256, out}`（写入 `--out`；`--stdout` 才打二进制） |
| `health` | 内核自检 | `GET /api/health` | `{status, kernel}` |
| `help` / `version` | 自描述（AI 发现用） | 静态 | `help --json` → `{commands:[{name,summary,flags,phase}], schema_version}` |

### 4.3 Phase 2：交付链路（导出/导入/服务）

| 命令 | 作用 | 说明 |
| --- | --- | --- |
| `export <kind>` | 先 `eval` 再 `POST /api/export/<kind>` | kind ∈ `stp/step/igs/iges/dxf/hlr_dxf/hlr_svg/stl/drawing_dxf/drawing_svg`；输出 `{ok,kind,path,bytes,sha256}`；`--part-name` 透传 |
| `import <fmt> <path>` | `POST /api/import/<fmt>`（body = `{"path": ...}`） | fmt ∈ `stp/step/dxf/iges/igs`；输出内核原响应（activated / summary / refusal） |
| `serve` | 启 HTTP + 内嵌 UI（原 `--serve`） | `--port/--ui/--open`；旧 flag 形式继续可用 |
| `mcp-stdio` | MCP stdio 传输（原 `--mcp-stdio`） | 给 AI 客户端直接接 |

### 4.4 Phase 3：AI 工具面

| 命令 | 作用 | 说明 |
| --- | --- | --- |
| `capabilities` | 列出 29 个 MCP 工具（与 MCP `tools/list` 同源） | `--schema` 附带 inputSchema；`--compact` 给 AI |
| `mcp-call <tool> [json]` | 调用任意 MCP 工具 | 例：`mcp-call aether_measure_spatial_distance '{"face_a":2,"face_b":7}'`；错误 → 退出码 3 + 原因 |
| `mcp-batch <file.jsonl>`（新增，可选） | 一行一个 tools/call，单进程顺序执行 | 给 AI 省去反复冷启动 |

### 4.5 Phase 4：命令面 parity（把 UI 的 76 条静态命令映射完）

- 选择态命令（measure/mass/dfm/interference/audit…）在 UI 里依赖"当前选择"，CLI 改为**显式参数**：
  `--faces 2,7 --edges 5 --step 4`；
- `context.*`（4 条）标 `not_applicable`，理由：需要 GUI 悬停/选择上下文，CLI 用显式 id 参数等价表达；
- 产出 `docs/cli_parity.json`（人审过的机器可读清单）：`{command_id, cli, status: covered|not_applicable|deferred, reason}`。

### 4.6 Phase 5：脚本/会话（AI 长任务）

| 命令 | 作用 |
| --- | --- |
| `script <file.json>` | 单进程顺序执行多条 CLI 命令（共享内核状态），失败即停（`--keep-going` 可选），输出逐条结果数组 |
| `--session-dir <dir>` | 源/选择/参数持久化，跨进程续接（可选，不默认） |
| `watch <file>` | 文件变化自动 re-eval（可选；面向人类，不面向 AI） |

---

## 5. JSON 契约与退出码

### 5.1 成功信封

```json
{
  "ok": true,
  "schema_version": "1.0",
  "command": "steps",
  "status": 200,
  "view": "projection",
  "data": { "step_count": 5, "steps": [ ... ], "parameters": [ ... ] }
}
```

### 5.2 失败信封（示例为真实内核 422）

```json
{
  "ok": false,
  "schema_version": "1.0",
  "command": "eval",
  "status": 422,
  "error": {
    "kind": "refused",
    "reason": "Evaluation failed: fillet: requested 200.000 mm cannot be built on this selection: ...",
    "detail": "stale_state_cleared=true"
  }
}
```

### 5.3 退出码（稳定 API，不许改语义）

| 码 | 含义 | 触发 |
| --- | --- | --- |
| 0 | 成功 | 2xx 且 `ok:true` |
| 2 | 用法错误 | 未知命令/缺参数/互斥参数/文件不存在 |
| 3 | **内核拒绝** | HTTP 400/404/409/422、JSON-RPC 工具错误、显式 `refused` |
| 4 | 内核故障/内部错误 | HTTP 5xx、panic 兜底、序列化失败 |
| 5 | IO 错误 | 读写 `--out`/stdin/临时文件失败 |

### 5.4 输出纪律

- stdout = 恰好一个 JSON 文档（`--json`/默认）或二进制（仅 `--out`/`--stdout`）；**绝不复用 stdout 打日志**；
- stderr = 人类可读进度/警告（AI 默认忽略）；
- 默认 **compact**（省 token，AI 友好），`--pretty` 给人；`eval --no-mesh` 默认开启（mesh 走 `snapshot` 二进制）；
- `schema_version` 出现在每个信封；新增字段不升版本，删除/改语义必须升 major。

---

## 6. 与 WebUI / HTTP 的一致性验收（机器可验，最重要的部分）

| # | 验收项 | 方法 | 判据 |
| --- | --- | --- | --- |
| C1 | 双路快照等价 | 同一组 20 个源（示例件/6 类特征/布尔/失败用例）分别走 CLI 进程内 dispatch 与真实 `serve` HTTP（临时端口） | 规范化 JSON 深度相等（剔除 `execution_time_ms`） |
| C2 | 导出字节等价 | `export stp/igs/stl/dxf` vs `POST /api/export/*` | SHA-256 完全相同（复用 `aether_app::sha256`） |
| C3 | 导入回读等价 | `import step` 同一文件两条路径 | `activated/summary` 字段相同，体积差 0 |
| C4 | 命令面 parity | 读 `docs/cli_parity.json`，对 76 条静态命令逐条断言 `--help --json` 里存在映射 | covered+not_applicable+deferred = 76，且 not_applicable 必须有 reason |
| C5 | 诚实失败 | 12 个失败用例（语法错/未知算子/几何不可行/超范围参数/坏 STEP） | 退出码 ∈ {3,4}，`ok:false`，`error.reason` 含内核原句，且 `--out` 不落文件 |
| C6 | 离线可跑 | 空 PATH + 临时空目录（照抄 `wp_i5_offline_ui`） | `eval/steps/capabilities/export` 全部成功 |
| C7 | 确定性 | 同输入连跑两次 | 除耗时字段外逐字节相同；`export` 字节相同 |
| C8 | 文档一致 | 脚本比对 `--help --json` 与 `docs/CLI.md` 的命令/参数表 | 0 差异 |

---

## 7. AI 操作契约与验收任务（"更好操控"的量化证明）

### 7.1 AI 操作契约（写进 `docs/CLI.md`）

1. **一次调用一个动作**，不要求 AI 维护坐标/像素/DOM；
2. 每个命令的输入输出都是自描述 JSON（`help --json`/`capabilities --json` 可发现）；
3. 失败可自动修正：`error.reason` + `status` + 退出码足以让 AI 改参数重试；
4. 幂等：重复执行同一 `eval` 结果一致；`export --out` 先临时文件再原子替换；
5. 状态显式：`--script` 内命令序 = GUI 会话序，禁止隐式全局状态。

### 7.2 验收任务集 T1–T10（只允许 CLI，禁止截图/CDP）

| # | 任务 | 期望 |
| --- | --- | --- |
| T1 | 发现能力：`help --json` + `capabilities --json` | AI 能列出命令与 29 工具 |
| T2 | 建模：box + 4 孔 | `eval` 输出 5 步，`is_watertight=true` |
| T3 | 特征：圆角/倒角/抽壳 | 各自新增 1 步且体积变化方向正确 |
| T4 | 布尔：并/减/交 | 体积与闭式解一致（复用 S 类判据） |
| T5 | 参数扫描：改 `param` 重算 | 两步体积单调/符合预期 |
| T6 | 测量：质量/质心/惯量 | 与 UI/W9 基线一致 |
| T7 | 干涉 + DFM | 输出结构化结论（含 not_covered 时如实披露） |
| T8 | 导出 STP 并校验 | 文件存在、sha256 记录、重解析体积一致 |
| T9 | 导入 STEP 回读 | `activated` + 体积一致 |
| T10 | 失败恢复：构造 422 → 读原因 → 改参数 → 成功 | 全程无需人工/截图 |

**通过线**：10/10；每条 1–3 个命令；总 AI token 与耗时记录在 `docs/evidence/waves/W10_CLI/AI_LOOP.md`；
与 W9 的 CDP 基线对比（当时需要截图/坐标）作为"更好操控"的证据。

---

## 8. TUI 深度设计（可选，Phase 6；依赖已获批准）

### 8.1 定位

TUI = **给人在终端看的近似 GUI**，不是 AI 的接口。默认不编译、不影响 CLI 体积与启动时间。

### 8.2 布局映射（"看起来一样"的具体含义）

| WebUI 区域 | TUI 实现 | 一致性等级 |
| --- | --- | --- |
| AppBar（品牌/文档/LIVE 胶囊/延迟/⌘K/信息/更多） | 顶部 2 行状态栏；状态词沿用六状态词汇 | 信息一致，视觉近似 |
| MenuBar（文件…帮助 7 菜单） | 顶部菜单行；`F10`/`Alt` 展开；子菜单浮层 | 命令 id 一致 |
| CommandBar（stage + 14 命令 + 折叠） | 第三行；`1-9/字母` 快捷键与 WebUI 相同 | 语义一致 |
| 左 dock（设计历史/特征树/代码） | 左栏 Tabs + 树（折叠/选择/回滚） | 数据一致 |
| 视口 | 中央区域（§8.3 三档） | 信息一致 / 画面分档 |
| 右 dock（属性/参数） | 右栏 Tabs；参数行可编辑 | 数据一致 |
| 底部时间线（5 步/速度/回滚） | 底部行 + 进度条 | 数据一致 |
| 状态栏（后端/步/单位/选择/水密/警告/消息） | 底部状态行，六状态词汇 | 完全一致 |
| ⌘K 命令面板 / 帮助 / 关于 | `:` 或 `Ctrl+K` 浮层；`?` 帮助 | 语义一致 |

### 8.3 3D 视口三档策略（按终端能力探测降级）

| 档 | 技术 | 依赖 | 适用 | 局限 |
| --- | --- | --- | --- | --- |
| **S1（默认）** | 从 snapshot mesh 做等轴测投影 → ASCII/ANSI 线框 + 明暗字符 + 坐标轴/包围盒 | 零新依赖 | 所有终端 | 不是"真渲染"，无材质/光照 |
| **S2（可选）** | `aether_render::gpu_offscreen::render_mesh_offscreen_png` 出真实帧 → kitty graphics / iTerm2 OSC1337（base64 PNG）/ sixel（自写编码器） | 复用现有渲染 crate（wgpu 已是可选依赖） | 支持图形协议的现代终端 | 终端兼容性、无流畅动画 |
| **S3（不承诺）** | 实时 WebGL 级动画 | — | — | 明确不做 |

探测顺序：`$KITTY_WINDOW_ID` → `$TERM_PROGRAM=iTerm.app` → `$TERM` 含 sixel 能力（DA1 查询）→ 回退 S1。

### 8.4 交互与测试

- 键位：与 WebUI 命令层同 id 的快捷键映射（`F` 适配、`1..7` 视图、`⌘K`→`Ctrl+K`、`Esc` 取消）；
- 鼠标：可选（crossterm mouse capture），不承诺拖拽；
- 测试：ratatui `TestBackend` 金样（5 屏 × 2 尺寸 × 明暗），panic hook 保证终端属性恢复，
  CJK 宽度（`unicode-width`，注意该依赖需批准）、30fps 上限防抖、非 TTY 时自动降级为 CLI 输出。

### 8.5 依赖与离线构建

- 候选：`ratatui 0.29` + `crossterm 0.28`（+ `unicode-width`）；**已实测 crates.io 可达（HTTP 200）**；
  本机 `~/.cargo/registry` 现有 716 个缓存 crate 中**没有**这两个 → 需要联网拉取一次；
- 离线交付要求：`cargo vendor` 或 `cargo fetch` 后提交 `vendor/`（或 `.cargo/config.toml` 指向 vendor），
  并把 TUI 放在默认关闭的 feature，保证 `cargo build -p aether-app` 在无网环境仍可构建；
- 门禁：TUI feature 必须单独跑一次 `cargo test -p aether-app-tui --features tui`，并纳入 W10 门禁脚本。

---

## 9. 里程碑（WP 拆分、验收、证据、估算）

> 沿用本项目流程：每个 WP = 一个实现子代理 + 一个独立无记忆审查 + `REVIEW.md` + 门禁 + 证据目录。
> 估算按"轮"（1 轮 ≈ 一次完整的实现+审查+门禁闭环）。

### W10.0 计划冻结（本轮）
- 交付：本文件；范围/契约/验收矩阵评审通过。
- 退出条件：用户对 §11 的 4 个开放决策给出选择。

### W10.1 CLI 骨架（无新依赖）
- 范围：`crates/aether-app/src/cli.rs`（子命令路由/参数解析/信封/退出码）+ `shell.rs`（从 `main.rs` 抽出 serve，供 CLI 复用）；
  命令：`eval/steps/snapshot/health/help/version`；`main.rs` 顶部嗅探子命令（旧 flag 不变）。
- 验收：`crates/aether-app/tests/wp_w10_cli_core.rs` 6 条（help/eval JSON/失败诚实/--file/--source/stdin/退出码）；
  `cargo fmt/clippy/test -p aether-app` 全绿。
- 估算：1 轮。

### W10.2 交付链路
- 范围：`export/import/serve` 子命令 + 原子写 + `sha256` 输出 + `--part-name`。
- 验收：`wp_w10_cli_delivery.rs`（导出字节与 HTTP 一致、坏 STEP 拒绝、`--out` 失败不落文件、离线空 PATH 跑通）。
- 估算：1 轮。

### W10.3 AI 工具面
- 范围：`capabilities/mcp-call/mcp-stdio`（别名）+ `--compact` + `schema_version` 冻结。
- 验收：29 工具逐个 smoke（无副作用的 20 个真调用 + 其余参数校验拒绝），`capabilities` 与 MCP `tools/list` 逐字一致。
- 估算：1 轮。

### W10.4 命令面 parity
- 范围：`docs/cli_parity.json`（76 条静态命令逐条映射）+ `params/rollback/measure/mass/dfm/interference/audit/anchors/scan` 等选择态命令的显式参数。
- 验收：C4 矩阵测试 0 缺口；`context.*` 4 条有理由。
- 估算：1–2 轮（依赖 W10.1/W10.2）。

### W10.5 脚本/会话
- 范围：`script`（单进程多命令）、`--session-dir`（可选）、失败即停/`--keep-going`。
- 验收：T1–T10 用 `script` 一次跑完；进程数/耗时对比表。
- 估算：1 轮。

### W10.6 TUI（可选，独立 crate）
- 范围：S1 视口 + 全屏布局 + 键位 + 金样测试；S2 视口（终端图形）作为第二轮。
- 验收：5 屏金样 ×2 尺寸 ×明暗；终端恢复；CJK 宽度；非 TTY 降级。
- 估算：2–3 轮。

### W10.7 文档 / 打包 / 发布
- 范围：`docs/CLI.md`（命令表 + JSON schema + 退出码 + AI 契约 + 例子）、`--help` 一致性测试、
  bash/zsh/pwsh 补全、README 入口、发布说明；`serve` 保留为 WebUI 入口。
- 验收：C8 文档一致检查进 CI；`gates.sh W10` → **ALL_GATES=1**；AI_LOOP.md/证据归档。
- 估算：1 轮。

关键路径：W10.1 → W10.2 → W10.4 → W10.7；W10.3 可与 W10.4 并行；W10.5/W10.6 在主线之后。
**总估算：8–10 轮**（不含 TUI 则 5–6 轮）。

---

## 10. 风险与对策

| # | 风险 | 影响 | 对策 |
| --- | --- | --- | --- |
| R1 | 双前端（CLI/TUI/WebUI）维护成本 | 长期漂移 | CLI 直接复用 `dispatch_http`（零逻辑重复）；parity 矩阵 + C1/C2 测试把漂移变成红灯 |
| R2 | 每次进程新建内核的冷启动 | AI 多命令慢 | 实测基准（见下）；`--script` 单进程；必要时 `--warm` 预热或缓存 |
| R3 | 大 mesh JSON 撑爆输出 | 截断/慢 | `eval` 默认 `--no-mesh`；mesh 走 `snapshot` 二进制 + sha256 |
| R4 | 二进制写 stdout 被污染 | 数据损坏 | 二进制只允许 `--out`/显式 `--stdout`，且 stdout 同流不混 JSON |
| R5 | Windows 控制台 UTF-8 / CJK 对齐 | 乱码 | Phase 1 文档标注；Phase 7 做 `chcp 65001` 探测/`--ascii`；TUI 用 `unicode-width` |
| R6 | 退出码/JSON 契约被后续改动破坏 | AI 失效 | `schema_version` + 契约测试 + 变更需在 `docs/CLI.md` 记 breaking 说明 |
| R7 | `context.*`/选择态语义在 CLI 丢失 | parity 缺口 | 显式 `--faces/--edges/--step` 参数（与 GUI 选择等价）；无法等价者标 `not_applicable` + 理由 |
| R8 | TUI 依赖拉取/联网构建 | 离线交付破功 | 默认关闭 feature；`cargo vendor` 提交；无网机只跑 CLI |
| R9 | MCP 工具与 CLI 能力漂移 | AI 看到的能力与实际不符 | `capabilities` 从 `list_mcp_tools()` 同源生成，测试逐字比对 |
| R10 | 内核单实例内存（OCCT） | 大数据集 OOM | CLI 串行、不做并发；`script` 按序执行；dataset 上限文档化 |
| R11 | 用户期望"像素级一样" | 验收争议 | 本计划 §1.1/§8.2 明确"信息结构一致"的边界；TUI 三档如实分档 |

性能基准（W10.1 必须测）：
- `aether-app health` 冷启动 → 首个 JSON ≤ 500 ms（目标）；
- `eval` 示例件 ≤ 现有 HTTP 路径耗时 +10%（同进程应更快）；
- `export stp` 示例件 ≤ 现有路径耗时。

---

## 11. 需要拍板的开放决策（4 个，各有推荐）

| # | 决策 | 选项 | 推荐 |
| --- | --- | --- | --- |
| Q1 | 命令名/二进制 | (a) 只用 `aether-app <cmd>`；(b) release 另附 `aether.exe` 副本 | **(b)**：不破单 exe，同时符合"像嘉立创 CLI"的直觉 |
| Q2 | 双击默认行为 | (a) 仍启 WebUI；(b) 改为 CLI/TUI；(c) 安装时可选 | **(c)**：默认保持 WebUI（不动既有交付/测试），README 给 CLI 用法 |
| Q3 | JSON 默认形态 | (a) compact（AI 省 token）；(b) pretty（人读） | **(a)**，`--pretty` 给人；文档写明 |
| Q4 | TUI 是否本轮后立即做 | (a) 先 CLI（W10.1–W10.4），TUI 单独立项；(b) 并行 | **(a)**：AI 主路径优先；TUI 作为独立 W10.6 |

---

## 12. 本轮实际改动范围（诚实记录）

- **未写任何 CLI 实现代码**；
- 探索期我曾创建 `crates/aether-app/src/shell.rs`（把 serve 逻辑抽出的草稿），**已删除、从未接线**，仓库回到 `47985ab` 的干净状态；
- 未改 UI/内核/测试/门禁；`git status` 仅剩既有的未跟踪 `docs/evidence/plan_review/*.log`；
- 本文件是唯一新增交付物（另可附一条 README 链接，待确认）。

---

## 13. 参考（本计划依据的仓库事实）

| 文件 | 用途 |
| --- | --- |
| `crates/aether-app/src/server.rs:30` | `LiveAppBackend::dispatch_http` 唯一接缝；全部路由与响应 schema |
| `crates/aether-mcp/src/tools.rs` | 29 个 MCP 工具与 `dispatch_mcp_tool` |
| `apps/workbench-ui/src/commands/catalog.ts` | 80 条命令目录（76 静态 + 4 `context.*`） |
| `apps/workbench-ui/src/commands/dsl.ts` | 算子表/默认参数（CLI 与 UI 共用语义） |
| `crates/aether-app/tests/wp_i5_offline_ui.rs` | 离线验收范本（空 PATH + 临时目录） |
| `crates/aether-render/src/gpu_offscreen.rs`、`headless_vlm.rs` | TUI S2 真实帧渲染 |
| `docs/evidence/gui_waves/W9/DEFECT_REPORT.md` | W9 基线（顶栏遮挡修复、UI 551 测试、真实窗口验证） |
| `apps/desktop-shell/README.md` | 现有交付形态与 Tauri/Electron 决策记录 |
| `docs/evidence/gui_research/03_industrial_cad_ux_patterns.md`（P2-8） | 原生壳迁移的历史评估 |
