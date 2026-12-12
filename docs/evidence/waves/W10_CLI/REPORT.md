# W10 · CLI-first 交付报告（2026-12-12）

> **范围**：`docs/CLI_PLAN.md` 的 W10.1 / W10.2 / W10.3 / W10.4 / W10.5 / W10.7。
> **W10.6（TUI）不实施**，依据计划 §11 Q4 的推荐 (a)：先交付 AI 主路径，TUI 单独立项。
> **结果**：22 条命令落地；C1–C8 验收矩阵全部有机器判据；全量门禁见 §6。
> **提交**：见仓库 `git log`（本轮为单个 `feat(cli)` 提交 + 文档提交）。

---

## 1. 一句话

`aether-app <command>` 现在是 AI 可操控的第一入口：**同一进程内**调用 `LiveAppBackend::dispatch_http`，
不占端口、不需要浏览器、不依赖 Node；stdout 恰好一个 JSON 文档，退出码 0/2/3/4/5 是稳定 API；
WebUI 与 HTTP 服务保留为人类视图（`serve` 子命令与旧 `--serve` 并存）。

## 2. 命令面（22 条，`help --json` 同源）

| phase | 命令 | 说明 |
|---|---|---|
| 1 | `eval` `steps` `snapshot` `health` `help` `version` | 读与算；`eval` 默认 `include_mesh=false`，mesh 走 `snapshot --out` |
| 2 | `export <kind>` `import <fmt>` `serve` | 10 个导出 kind；导入回读；HTTP+内嵌 UI |
| 3 | `capabilities` `mcp-call` `mcp-stdio` | 30 个 MCP 工具同源清单（K1 新增干涉工具）；JSON-RPC 直通 |
| 4 | `params` `rollback` `measure` `mass` `dfm` `interference` `audit` `anchors` `scan` | 选择态命令的显式参数版 |
| 5 | `script <file.json>` | 单进程多命令，共享内核工作区 |

`help --json` 的 `phase/usage/flags` 与 `docs/CLI.md` 由 C8 测试逐字比对。

## 3. 验收矩阵（`CLI_PLAN` §6）

| # | 判据 | 判定 | 证据 |
|---|---|---|---|
| **C1** | CLI 进程内 dispatch 与真实 HTTP 双路等价 | ✅ **PASS**（6 个源，1e-9 相对容差） | `wp_w10_cli_contract::c1_cli_eval_equals_the_http_route_for_every_source` |
| **C2** | 导出字节与 HTTP 完全相同 | ✅ **PASS**（15697 B 逐字节相等，sha 前缀 `d1e93a78e6f4f342`） | `wp_w10_cli_delivery::cli_export_is_byte_identical_to_the_http_export` |
| **C3** | 导入回读等价 | ✅ **PASS**（`activated=true`、体积 4000 mm³ 相对误差 <1e-6） | `wp_w10_cli_delivery::import_stp_activates_the_body_the_export_just_wrote` |
| **C4** | 命令面 parity 无缺口 | ✅ **PASS**（90 条 entry，`covered+not_applicable+deferred = 90`） | `wp_w10_cli_selection` + `docs/cli_parity.json` |
| **C5** | 诚实失败 | ✅ **PASS**（语法错→3、用法→2、坏 STEP→3、写盘→5；`--out` 不留残骸） | `wp_w10_cli_contract::c5_*` + 各模块 |
| **C6** | 空 PATH 离线可跑 | ✅ **PASS**（`health/version/help/eval/steps/capabilities/export stp` 全绿） | `wp_w10_cli_contract::c6_the_cli_runs_offline_with_an_empty_path` |
| **C7** | 确定性 | ✅ **PASS**（两次 `steps` 除耗时字段外相同） | `wp_w10_cli_contract::c7_*` |
| **C8** | 文档与 `--help` 一致 | ✅ **PASS**（命令全覆盖 / usage 逐字 / 退出码 / 无幽灵命令 / parity 数字） | `wp_w10_cli_docs`（5 条） |

**C1 的口径**（重要）：OCCT 支撑的特征在两个内核实例之间会有**末位抖动**（实测 `-2.0030704868015242e-16` vs
`-2.003070486801524e-16`），因此比较用 **1e-9 相对容差**；整数/字符串/布尔仍逐字相等。这不是 CLI 引入的差异，
把它写成"逐字节相等"会是假门禁。

## 4. AI 闭环 T1–T10（`AI_LOOP.md`）

**10 PASS / 0 PARTIAL / 0 伪造**（T7 于 2026-12-12 K1 补齐干涉通道后转 PASS）；另加一条 T-rb 回滚：

| 任务 | 结果 |
|---|---|
| T1 发现能力 | ✅ 22 命令 / 29 工具 |
| T2 建模 box + 4 孔 | ✅ 5 步全 watertight，V=15214.602 与闭式解一致 |
| T3 圆角/倒角/抽壳 | ✅ 4000→3839.032 / 4000→3793.000 / 32000→8672.000 |
| T4 布尔并/减/交 | ✅ 8000.000 / 3214.602 / 785.398，减+交=4000 逐位闭合 |
| T5 参数扫描 | ✅ 80000/160000/240000 严格单调 |
| T6 质量/质心/惯量 | ✅ 质心 [10,10,5]、m=0.0314 kg；解析盒惯量 `null`（契约 D5 已知） |
| T7 干涉 + DFM | ✅ DFM 出 1 条 `DFM-MOLD-001`；干涉 4000 mm³ / 间距 80 mm（`exact_triangle_mesh`） |
| T8 导出 STP + 校验 | ✅ 34544 B、sha256 记录、重解析体积一致 |
| T9 导入 STEP 回读 | ✅ `activated=true`、体积逐位相同 |
| T10 失败恢复 | ✅ 422 原句 → 改参数 → 成功 |

`script` 把 T1–T10 串成 **18 条命令 / 1 进程**：`executed=18`、`failed_at=13`（T7 干涉）、exit 3；
**1 进程 481 ms vs 18 进程 852 ms（≈1.77×）**。冷启动 `health` ×5 中位 **18.2 ms**（目标 ≤500 ms）。

## 5. parity：90 条 vs 计划里的 76 条

`catalog.ts` 实测 **86 条静态 + 4 条 `context.*` = 90**（计划写 76+4=80，UI 目录后来长大了；`cli_parity.json`
里保留了 `plan_reference` 与 `counting_rule` **记录差异而不改历史文档**）。当前分布：

- **covered 14**：`file.open`→`eval --file`、`model.rebuild`→`eval`、`inspect.measure/massProperties/watertight/parameters/tolerance/tree`→`measure/mass/steps/params/steps`、`inspect.dfm`→`dfm`、`inspect.designTable`→`scan --table`、`help.palette/about`→`help --json/version`；
- **not_applicable 39**：视图相机/着色/取景、面板开关、撤销重做、设置等 GUI 专属；4 条 `context.*` 全在此类（显式 id 参数等价表达）；
- **deferred 37**：`model.*` 23 条（UI 算子模板 vs `eval --source`）、`edit.deleteFeature`、`inspect.material`、`view.section.*`、`deliver.*`（W10.2 由另一代理验收，本文不改判）。**`rollback` 与 `interference` 已于 2026-12-12 从 deferred 转 covered**（K1 补齐内核产品通道）。

逐条理由在 `docs/cli_parity.json`；**没有一条 deferred 被写成 covered**，也没有为了凑数把 `mcp-call` 绕过算作达标。

## 6. 门禁

| 项 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | CLEAN |
| `cargo clippy --workspace --all-targets -- -D warnings` | CLEAN |
| W10 测试 | **79 passed / 0 failed**（core 11 + delivery 13 + ai 9 + selection 20 + script 15 + docs 5 + contract 6）；K1 的内核通道另有 **11** 条（`wp_w10_kernel_channels`） |
| 全量门禁（K1/K2 收口后第二次） | **`ALL EXECUTED GATES PASS`**：audit exit 0（P0=P1=P2=0）、fmt CLEAN、clippy CLEAN、`cargo test --workspace` **926 passed / 0 failed**（原始输出 `docs/evidence/waves/W10_CLI/gate_full.log`） |
| FSEC 门禁 | 不受影响：`audit --strict` 仍 P0=P1=P2=0（同一全量门禁脚本第一步） |

## 7. 未做 / 诚实边界

1. **TUI（W10.6）**：按 §11 Q4(a) 单独立项，本轮零代码。
2. **`mcp-batch` / `--session-dir` / `watch` / shell 补全**：计划中标为"可选"，未实现，`docs/CLI.md` §9 已列。
3. **`export dxf`**：内核 sheet-metal 通道恒 `unavailable`（501）。CLI **诚实拒绝**（exit 4 + 内核原句），不写空文件、不改指 `hlr_dxf` 冒充。
5. **`serve` 的 stdout**：`LiveAppBackend::serve_blocking` 有一行 legacy 播报打到 stdout（`server.rs` 未改），所以 `serve` 不满足"单 JSON"纪律——文档如实标注。
6. **`script` 内 panic**：`run_with_io` 的上层兜底会整份脚本报一条 `kernel(4)`，已执行命令的 `results` 不保留（已知边界）。
7. **冷启动**只有热缓存 data（debug 构建），**未测冷盘首发**，不声称冷盘数字。
