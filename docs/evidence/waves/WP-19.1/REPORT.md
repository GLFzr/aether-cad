# WP-19.1 报告

`Rust SessionHub`、统一 Undo/Redo、SSE/Ack 实时控制总线、`aether --live` / `aether ui` / `aether edit`

- 分支 `task/wp-19-1` · 工作树 `G:/newcad/.worktrees/wp-19-1` · 基线 `master @ d31ecfe`
- 私有 target `G:/newcad/target/wt/wp-19-1` · `OCCT_ROOT=target/occt-prebuilt/occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`
- 零新增 Rust crate 依赖（`Cargo.toml` / `Cargo.lock` 未改）：只有 `std::sync`、`std::net`、`std::time`、`std::path` 与仓库自带 `crate::sha256`
- 判据三数（口径见 §2.1）：**fixed = 24 / resolved = 24 / not_covered = 0**（分母是 WP-19.1 自己的 24 条判据）

---

## 1. 做了什么（逐条对应计划 §Phase 19 / WP-19.1 的动作编号）

### 动作 1 —— `SessionHub` 多文档会话中枢 + `JobManager` 异步队列

| 项 | 落地 |
| --- | --- |
| 拆分 `server.rs:42` 粗粒度锁 | `LiveAppBackend` 从「一个 `Mutex<AetherMcpServer>`」变成三件：`mcp`（内核，仍是单线程串行）、`hub`（`Arc<SessionHub>`，文档/历史/镜像/订阅者）、`jobs`（`JobManager`）。**`/api/health` 与整条控制面在内核锁之外应答**，这就是 `< 5 ms` 的实现方式，不是把锁调小 |
| `DocumentState` | `doc_id / path / dirty / source_code / snapshots / selected_tnp_ids / active_stage / sketch_dof / eval_generation / updated_at_ms`；`snapshots` 是 `SnapshotRef`（步号/特征/算子/前后体积/水密），**不是**整包 `ConstructiveStepSnapshot`——把几百 KB 网格塞进 `/api/health` 前面的锁里，正是本 WP 要拆掉的那个错误 |
| 统一 Undo/Redo 事务栈 | `push_transaction` / `take_undo` / `complete_undo` / `take_redo` / `complete_redo` 是**唯一**的入栈与出栈口。事务存 `DocCheckpoint{source_code, step_count, selected_tnp_ids, active_stage}`，撤销时**重新求值恢复出来的源码**，所以看到的时间线是内核自己算的，不是缓存副本。GUI 的 `Ctrl+Z` 与 CLI 的 `ui undo` 调的是同一个方法 |
| 一条纪律（写进代码注释与测试） | 「文档的第一个程序是它的出身，不是一次编辑」：`before.source_code` 为空时不入栈。否则第一次求值会留一条"撤到无文档"的历史，而那是任何调用方都无法处理的状态 |
| `jobs.rs` | `JobManager::submit(kind, label, total, work)`，闭包按步执行；`queued → running → (每步 job_progress) → completed|failed`，**panic 捕获**（`failed` + 原因，绝不 `completed`），`done` 在一步真正返回 `Ok` 之后才 +1，失败即停不重试 |

### 动作 2 —— SSE + UI 控制指令队列 + 模块化路由

| 端点 | 语义 |
| --- | --- |
| `GET /api/session/events` | 真 `text/event-stream`：`Connection: close` + **无** `Content-Length`（唯一一种 `EventSource` 不需要分块编码就能读的流式框架），2 s 一次 `: keep-alive` 注释行保活，`seq` 单调递增便于断线判断丢帧。推 `session_ready` / `doc_updated` / `snapshot_ready` / `ui_command`（带 `cmd_id`）/ `job_progress` |
| `POST /api/ui/state` | GUI 上报镜像：`camera_pose / display_style / stage / active_tab / selected_tnp_ids / sketch_dof / open_panels`。**缺键保留旧值**（只报相机的客户端不该被当成"顺便把显示风格重置"）；类型错则 400 点名字段 |
| `POST /api/ui/command` + `POST /api/ui/ack` | 指令由 hub 生成 `cmd_id`、广播、**阻塞等 ack**（上限 5 s，可用 `wait_ms` 调小）；超时 → `504` 并**撤销等待者**（迟到的 ack 会被判 "unknown cmd_id"，不会被误当成功）。ack 的 `ui_state` 在唤醒调用方**之前**并入 hub 镜像，所以"回执已收到"与"镜像已是最新"不可能被观察成乱序 |
| `undo` / `redo` / `state` | 这三条由 **hub 自己执行**（事务栈在 Rust 里），不需要 GUI；其余 9 条才是 `ui_command`+ack |
| `POST /api/sketch/solve` | 直通 `aether_lang::sketch::solve_sketch_json`，本模块**不做任何自己的解析**（这是 < 10 ms 的原因），`invalid_request`→400、`invalid_input`→422、其余 200 且求解器 verdict 原样透传 |
| `POST /api/edit` | 直通 `BidirectionalAstRewriter`：`delete-feature` / `suppress` / `unsuppress` / `set-arg` / `set-param` / `reorder` / `upsert-args` / `upsert-sketch`；重写后**再求值**，`validated` 的含义就是"内核接受了改写后的程序" |
| `POST /api/jobs`、`GET /api/jobs[/<id>]` | 计划没有点名的两个端点，但 `job_progress` 事件与 "health < 5 ms（作业在跑时）" 这条判据**必须**有一个作业源，否则只能造假。故新增：`202`+`job_id`，`repeat` 让计时判据在快机器上也成立（每次迭代都是真求值） |
| 预留模块 | `routes/{assembly,drawing,sheetmetal,fea,eval}.rs` 五个空模块，已列进 `MODULES` 表：后续 WP **只填 `handle`**，不需要再动调度器 |

### 动作 3 —— CLI 双模、`aether edit`、`aether ui`

| 项 | 落地 |
| --- | --- |
| 默认无头模式 | **零改动**：`aether <cmd>` 仍走进程内 `dispatch_http`。`cli/live.rs::wants_live` 的三条口径：`--headless` 压过一切 → `--live` → `AETHER_LIVE` ∈ {1,true,TRUE,yes}（`AETHER_LIVE=0` 之类的值**不会**误连桌面窗口） |
| `--session <pid>` | 点名一个会话；pid 与记录不符按名字拒绝（`--session 1234 does not match the recorded session (pid 4321 …)`） |
| 会话发现 | `~/.aether/sessions/active.json`（`AETHER_SESSION_FILE` 整体改写），`{schema,pid,port,token,started_at,started_at_ms,url}`；服务端在 `bind` **之后**写入（记录不可能指向未监听的端口），退出时 `Drop` 删除**且只删属于自己的**那一条；指向死端口的记录被判 stale、删除、报明确错误 |
| `--live` 转发的命令 | `eval` / `edit` / `rollback` / `export` / `health`。其余命令**故意**不转发（`steps`/`snapshot` 转发只会加延迟，会话不会多知道任何事） |
| `main.rs` 全局参数 | `aether --live eval …` 里命令词不在 `argv[1]`，原来会掉进 legacy flag 分支跑到默认 demo（= "返回成功但什么都没做"）。新增 `reorder_global_flags`：把全局 flag 挪到命令词之后；**不是** CLI 命令的次词（`--serve 7878`、`--build-chassis out`）原样放过 |
| `aether edit` | headless：直接调重写器，打印/`--out` 新源码并如实标 `undoable:false`（没有会话就没有历史）；`--live`：交给会话应用+重求值+压栈 |
| `aether ui` | `state / camera / style / section / stage / panel / tab / select / exec / undo / redo / screenshot`；`screenshot` 要求 ack 回 `result.png_hex`（本 crate 无 base64 依赖，也**不新增**） |
| `docs/cli_parity.json` | `edit.deleteFeature` → `covered`（本轮要求）；同时把因本轮而**失实**的 `edit.undo` / `edit.redo` 也转 `covered`（`ui undo` / `ui redo` 走同一个 Rust 栈，实测见 §2），并把 `view.*`/`panel.*`/`view.section.*` 的理由补上口径说明（`aether ui` 驱动的是 **GUI 的**视口，不是 CLI 自己的，前端桥未落地前仍不算 covered） |

---

## 2. 完成判据自检

### 2.1 判据口径（先声明，避免"只报 resolved 说成修好了"）

- 分母 = WP-19.1 自己的 **24 条判据**（计划 §Phase 19 的 5 条完成判据 + 动作 1/2/3 拆出的 19 条可机器判定的子项，逐条见 2.2）。
- 本 WP **不产生 Gate-S 用例**（`cases/WP-19.1_*.json` = 0 条）：它不新增任何几何断言，只新增传输与会话层；Gate-S 是几何诚实仪器，在这一包没有可判对象。这一点写在 §5 以免被误读成漏交。
- `fixed` = 判据由"改成可判定的实现 + 实测通过"落实；`resolved` = fixed + 明确的显式拒绝路径（本包没有用拒绝消解任何一条 M 类能力，所以两数相等）。

### 2.2 逐条自检

| # | 判据 | 实测值 | 命令 / 证据 | 结论 |
| --- | --- | --- | --- | --- |
| 1 | `aether --live eval` 触发 SSE 事件推送 | 真跨进程：子进程 `aether-app --live eval` → 会话 SSE 收到 `event: doc_updated`；帧头 `id:1 session_ready → id:2 doc_updated → id:3/4 snapshot_ready` | `wp19_1_live_bus::live_eval_reaches_the_running_hub_and_is_pushed_over_sse`；`test_run_after_fix_evidence.log` | 通过 |
| 2 | `aether --live ui camera --view iso` 收到真实 Ack 并更新 `/api/ui/state` | 帧 `cmd_id=cmd-1-…`、`command={"kind":"camera","view":"iso"}`；计算线程回执 `ack.cmd_id` 相同、`ack.executed=true`；随后 `GET /api/ui/state` 的 `camera_pose.view = "iso"`、`selected_tnp_ids=["face:1","edge:2"]` | `ui_camera_command_waits_for_a_real_client_ack_and_updates_ui_state`、`live_ui_camera_prints_the_real_client_ack` | 通过 |
| 3 | CLI `edit` 改动可被 `ui undo` 回滚 | `--live edit delete-feature 1` → 源码 `bytes 140→54` 且逐字节等于只留 base；`--live ui undo` → 源码还原为两段原文、`undo_depth 1→0`、`redo_depth 0→1`；`ui redo` 再变回删除后版本。会话侧 `GET /api/session/state` 也是还原后的源码 | `cli_edit_is_rolled_back_by_ui_undo_through_the_shared_stack`、`live_edit_and_live_ui_undo_close_the_loop_across_processes` | 通过 |
| 4 | `/api/sketch/solve` < 10 ms | 20 次，**中位 348.9 µs**（p95 434.7 µs，最差 434.7 µs）；求解器内部 `elapsed_us = 81` | `sketch_solve_answers_under_ten_milliseconds` | 通过（余量 ~28×） |
| 5 | 默认无 `--live` 的 C1–C8 100% 不受影响 | 见 §2.3 | 两构建全绿 + `headless_eval_never_touches_a_running_hub` | 通过 |
| 6 | `DocumentState` 多文档 | 文档按 `doc_id` 建、按 tab 序返回；`record_evaluation` 只推进该文档 | `session_hub.rs` 单测 + `GET /api/session/state` | 通过 |
| 7 | 统一 Undo/Redo 事务栈 | 单测：CLI 写的事务被 "GUI 侧" 撤销；跨文档拒绝且**不弹栈**；相同快照不入栈 → `Ctrl+Z` 不会"按一下没反应" | `undo_and_redo_are_one_stack_for_every_origin` 等 4 条 | 通过 |
| 8 | `jobs.rs` 托管耗时任务且 health < 5 ms | 作业排队中 20 次 `/api/health`：**中位 208.6 µs**、p95 322.9 µs；作业记录可轮询到 `completed` | `health_stays_under_five_milliseconds_while_a_job_runs` | 通过（余量 ~24×） |
| 9 | SSE 四类事件齐全 | `doc_updated`/`snapshot_ready`/`ui_command` 由集成测试读真实字节；`job_progress` 由 `jobs.rs` 单测断言 `queued→running→…→completed` 全序列 | 见 #1/#2 + `a_job_runs_every_step_and_publishes_job_progress` | 通过 |
| 10 | `POST /api/ui/state` 镜像上报 | 缺键保留、类型错 400 点名；ack 的镜像落进 hub | `the_ui_mirror_merges_instead_of_resetting` | 通过 |
| 11 | `command`+`ack` 阻塞与 5 s 超时 | `wait_ms=300` 无 ack → **504** 且 < 5 s 返回，错误句点名「published to N connected client(s) but no ack arrived within 300 ms; the command was NOT executed」 | `ui_command_without_ack_times_out_with_an_explicit_error` | 通过 |
| 12 | `POST /api/sketch/solve` 接通 WP-20.2 | 同 #4 | 同 #4 | 通过 |
| 13 | `POST /api/edit` 接通 WP-20.3 | 同 #3 + 8 种 op 的解析/拒绝分支 | 同 #3 | 通过 |
| 14 | 预留 5 个空模块 | 5 个文件存在且已在 `MODULES` 表里被调用（返回 `None` = 不认领该路径） | `routes/mod.rs` `MODULES` | 通过 |
| 15 | 动态端口 `127.0.0.1:0` | `--serve 0` 子进程：会话记录里的 port **≠ 0** 且该端口真能 `GET /api/health`，记录里的 pid 等于子进程 pid | `serve_zero_publishes_the_ephemeral_port_it_bound` | 通过 |
| 16 | 每会话随机 `X-Aether-Token` | 两个会话 token 不同且长度 32；带**别人的** token → `401`；`/api/health` 永不要求 token | `every_session_gets_its_own_token` | 通过 |
| 17 | `{pid,port,token,started_at}` 落盘 + 退出清理 | 记录字段齐全（`parse_session_record` 缺字段即拒）；本会话退出删除自己的记录、**不删别人的**；被强杀的记录由消费者判 stale 并删除 | `the_session_file_is_published_and_only_removed_while_it_is_ours`、`serve_zero_…` | 通过 |
| 18 | 保留默认无头 `dispatch_http` | `dispatch_http(method,path,body)` 签名与行为不变（新增的是 `dispatch_http_with_headers`，旧函数一行委托） | `wp_w10_cli_contract` 6/6、`wp_w10_cli_core` 11/11 | 通过 |
| 19 | `--live` / `--session` / `--headless` / `AETHER_LIVE` | `wants_live` 四条口径单测；不匹配 pid 按名字拒绝 | `live.rs` 单测 6 条 | 通过 |
| 20 | `--live` 下 `eval/edit/rollback/export` 走 HTTP+Token | `eval`/`edit`/`rollback`/`export` 四条都有**真出进程**的实测：`rollback 0` 把会话文档截成 1 步；`export stp` 出 **15691 B**，`sha256=3154b358…` 与回执一致 | `live_rollback_and_live_export_run_on_the_sessions_kernel` | 通过 |
| 21 | `aether edit` 一级命令 + parity 转 covered | `help --json` 24 条含 `edit`/`ui`；`edit.deleteFeature` = `covered`；C4/C8 门禁绿 | `wp_w10_cli_selection::parity_matrix_…`、`wp_w10_cli_docs` 5/5 | 通过 |
| 22 | `aether ui` 12 个子命令 | 12 条全在 `SUBCOMMANDS`；payload builder 对 12 种形状逐条单测（半姿态、坏三元组、非法轴、缺参全部显式拒绝） | `cli/ui/commands.rs` 7 条单测 | 通过 |
| 23 | 会话记录/文档/历史可读 | `GET /api/session`（含 `guarded_routes` 与**未加锁的既有路由**说明）、`/api/session/state`、`/api/session/history` | 集成测试断言 + `ui state` 实测 | 通过 |
| 24 | 每一处"没做"都是显式拒绝 | 无会话 → 503 点名记录路径；有记录无监听 → 判 stale；ack 迟到 → 409；空文档编辑 → 409；坏镜像 → 400 | 见上 | 通过 |

### 2.3 C1–C8 "100% 不受影响" 是怎么证明的（本项目最强契约）

1. **没有动任何既有测试**：`git diff --name-only d31ecfe -- crates/aether-app/tests/` = **0 个文件**（新文件 `wp19_1_live_bus.rs` 是 untracked 新增）。既有测试名因此**不可能**被删改——这一条比任何计数都硬。
2. **既有套件全绿，逐条对号**：
   - C1 双路快照等价 / C2 导出字节等价 / C7 确定性 → `wp_w10_cli_contract` **6/6**
   - C3 导入回读 / C5 诚实失败 / C6 离线 → `wp_w10_cli_delivery` **13/13**、`wp_w10_cli_core` **11/11**、`wp_i5_offline_ui` 全绿
   - C4 命令面 parity → `wp_w10_cli_selection` **20/20**（含 `parity_matrix_matches_the_ui_catalog_exactly`）
   - C8 文档一致 → `wp_w10_cli_docs` **5/5**（含 `parity_summary_matches_the_matrix`、`usage_strings_match_the_binary_verbatim_once_each`）
3. **两构建都跑**：default **264 passed / 0 failed**（35 suites）、`--no-default-features` **216 passed / 0 failed**（35 suites）；analytic 构建没有变红。
4. **反向对照（本轮新增的绊线）**：`headless_eval_never_touches_a_running_hub` —— 起一个真会话 + 真 SSE 订阅，再跑**不加 `--live`** 的 `eval`：结果不得落到 SSE 上、不得在会话里建文档。任何"把 live 设成默认"的改动都会被这一条打红。
5. **锁序**：`mcp` → `hub` 单向（`apply_source`/`restore_checkpoint` 先取内核再写 hub；hub 的任何方法都不回调内核），`/api/mcp` 的同步在持有内核锁时只写 hub，方向一致。

### 2.4 门禁实测

| 门 | 命令 | 结果 |
| --- | --- | --- |
| 格式 | `cargo fmt --all -- --check` | **exit 0**，diff 0 行（`fmt_check.log`） |
| 静态（default） | `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | **exit 0**（`clippy_default.log`） |
| 静态（analytic） | `cargo clippy -j 2 --workspace --no-default-features --all-targets -- -D warnings` | **exit 0**（`clippy_analytic.log`） |
| 测试（default） | `cargo test -j 1 -p aether-app` | **264 passed / 0 failed**（`test_run_after_fix_default.log`） |
| 测试（analytic） | `cargo test -j 1 -p aether-app --no-default-features` | **216 passed / 0 failed**（`test_run_after_fix_analytic.log`） |
| 新增测试 | lib 31 条（`session_hub` 11 / `jobs` 6 / `cli::live` 6 / `cli::ui` 8）+ 集成 14 条 | 264 − 31 − 14 = **219 条既有测试**仍全绿（与 W2 的 app 218 相符） |

---

## 3. proven-red

- 文件：`docs/evidence/waves/WP-19.1/proven_red.json`；原始日志 `test_run_before_fix.log`、`test_run_before_fix_routes.log`
- 基线：**`d31ecfe`**（未改任何产品代码），测试文件只用了基线上**已存在**的 API（`LiveAppBackend::dispatch_http` / `serve_blocking` / `CARGO_BIN_EXE_aether-app`），所以在基线上**能编译**、失败在断言上而不是符号缺失上——这一点决定了下面的红是真的红。
- 修复前：`test result: FAILED. 0 passed; 12 failed; 0 ignored; 0 measured; 0 filtered out; finished in 64.22s`（exit 101）
- 计划点名的两条 proven-red 各自的原话：
  1. **"`server.rs` 无 SSE/UI 控制端点"** → `the_control_routes_exist_in_the_in_process_dispatch`：
     `WP-19.1 routes missing from dispatch_http: ["GET /api/session -> 404", "GET /api/session/state -> 404", "GET /api/session/history -> 404", "GET /api/session/events -> 404", "GET /api/ui/state -> 404", "POST /api/ui/state -> 404", "POST /api/sketch/solve -> 404", "POST /api/edit -> 404"]`
  2. **"`aether eval` 起新进程、运行中的 `serve` 内存无感知"** → `live_eval_reaches_the_running_hub_and_is_pushed_over_sse`：基线上面连会话都不存在（`the session hub must publish its discovery record at <scratch>/active.json (os error 2); aether --live has nothing to discover otherwise`），`--live` 不是传输、没有任何帧送到订阅者。
- 其余 10 条红各对应一个具体谎言（`ui camera`/`ui undo`/`sketch solve`/`jobs`/`serve 0`/`session token` 等），逐条写在 `proven_red.json` 的 `before_fix.tests[].lie`。
- 修复后：**同一个文件**（只多了 §6b 的两条 `--live rollback/export` 用例与几处 `[evidence]` 打印）14/14 绿。

---

## 4. 影响面

### 4.1 改了哪些文件

| 文件 | 性质 |
| --- | --- |
| `crates/aether-app/src/session_hub.rs`（新，~1 100 行含单测） | 会话中枢 |
| `crates/aether-app/src/jobs.rs`（新，~430 行含单测） | 异步作业队列 |
| `crates/aether-app/src/routes/{mod,session,ui,edit,sketch}.rs`（新） | 模块化路由 |
| `crates/aether-app/src/routes/{assembly,drawing,sheetmetal,fea,eval}.rs`（新，空模块） | 为 Phase 20–24 预留 |
| `crates/aether-app/src/cli/live.rs`（新）、`cli/edit.rs`（新）、`cli/ui/{mod,commands}.rs`（新） | CLI 双模 / `edit` / `ui` |
| `crates/aether-app/src/server.rs` | 三锁拆分、health 前置、SSE 分流、`/api/evaluate`+`/api/mcp` 写回 hub、`serve_in_background`、`read_http_request_full`、CORS 加 `X-Aether-Token`、`evaluation_failure_reason` 升 `pub(crate)` |
| `crates/aether-app/src/main.rs` | `--serve 0` 打印**真实**端口、`reorder_global_flags` |
| `crates/aether-app/src/cli/mod.rs` | 注册 `edit`/`ui`；`BOOLEAN_FLAGS` +`live/headless/disable/close`；live 拦截 |
| `crates/aether-app/tests/wp19_1_live_bus.rs`（新） | 14 条集成/端到端用例 |
| `docs/cli_parity.json` | `edit.deleteFeature`/`edit.undo`/`edit.redo` → `covered`（14/39/37 → **17/37/36**），`view.*`/`panel.*`/`view.section.*` 理由补口径 |
| `docs/evidence/waves/WP-19.1/**` | 本报告 + `proven_red.json` + 6 份日志 + `help_json.json` |

### 4.2 白名单之外的两处必要改动（请 Lead 裁决）

1. **`crates/aether-app/src/lib.rs`**：加了 3 行 `pub mod {jobs,routes,session_hub};`。`main.rs` 是**另一个 crate root**，模块声明只能落在 `lib.rs`；这是本 WP 能编译的必要条件，没有任何其他逻辑改动（+7 行，含注释）。
2. **`docs/CLI.md`**：C8 门禁（`wp_w10_cli_docs`）把文档与 `cli::commands()` **以及** `cli_parity.json` 的 summary 双向绑定——`every_command_appears_in_the_table`（每命令一行 + 表头 `命令 **N** 条`）、`usage_strings_match_the_binary_verbatim_once_each`、`parity_summary_matches_the_matrix`。**新增任何一级命令都必然要求改这一份文档**，而该测试自己的注释就写着「唯一合法的修法是 `docs/CLI.md`」。本轮改动范围严格限定为：表头 22→24、§2 表格加 `edit`/`ui` 两行、新增 §6.3 讲 `--live`/`--session`/`--headless`、§8.1 三个数字与两条清单、§8.2 两行（`edit.deleteFeature`、`view.section`）、§13 文件表 6 行。**未改任何既有命令行、未删任何断言。**

### 4.3 动没动契约 / 既有断言

- **契约（`aether-contracts`、`T15.0b_contract.md`）零改动**；`Cargo.toml` / `Cargo.lock` 零改动；`vendor/cadrum/**`、`tools/gate_s/**`、前端零改动。
- **既有断言零变更**：`crates/aether-app/tests/**` 的既有文件 0 个被修改；`src/server.rs` 内部 `#[cfg(test)]` 用例只多不少（`read_http_request` 加了 `#[cfg(test)]` 标注，它本来就只有那个测试在用）。
- 唯一被"改期望值"的地方是 `docs/cli_parity.json` 的 3 条状态 + summary 三数——理由与实测见 §2 #21 与 `test_run_after_fix_evidence.log`。

### 4.4 哪些**总表入口需要 Lead 波尾接线**

| 入口 | 现状 | Lead / 后续 WP 要做的事 |
| --- | --- | --- |
| `crates/aether-app/src/routes/mod.rs` → `MODULES` | 已列 9 个模块（4 实 + 5 空） | WP-23.1 填 `routes/assembly.rs::handle`，**不需要**动 `MODULES`；若新增模块文件（如 `routes/import.rs`），必须在 `MODULES` 追加一行——这是本文件唯一的总表，Lead 波尾核对一次即可 |
| `crates/aether-app/src/cli/ui/mod.rs` → `SUBCOMMANDS` + `commands::build` | 已列 12 个子命令 | WP-20.4（`cli/ui/sketch.rs`）、WP-21.3（`cli/ui/drawing.rs`）、WP-22.2（`cli/ui/style.rs`）会加子模块：需要 Lead 在 `SUBCOMMANDS` 与 `commands::build` 的 `match` 各加一行 |
| `apps/workbench-ui/src/commands/catalog.ts` | **未改** | `cli_parity.json` 的算术被 C4 断言（`entries.len() == ui_static_commands + context_commands`）。WP-19.2 若增删 UI 命令 id，必须同步重算 parity，否则 C4 会红（这是设计意图，不是坑） |
| `crates/aether-app/src/lib.rs` | 已加 3 个 `pub mod` | 见 §4.2(1)：请 Lead 确认可合并（否则本包不可编译） |
| `docs/CLI.md` | 已按 C8 要求更新 | 见 §4.2(2)：请 Lead 确认。**后续任何新增一级命令的 WP 都要改这份文档**，建议写进派单模板 |

---

## 5. 未解决 / 风险 / 需要 Lead 决策的点

### 5.1 需要 Lead 决策（3 条，都有推荐做法）

1. **`X-Aether-Token` 只护新控制面，不护既有数据面** —— 推荐保持现状。
   计划写的是「每会话随机 `X-Aether-Token`」，但把 token 加到 `/api/evaluate`、`/api/export/*`、`/api/mcp` 会同时打红两件事：C1（双路快照等价，测试里的 HTTP 客户端不带 token）与**已发布的前端 bundle**（WP-19.2 之前它只会发 `Content-Type`）。所以本轮口径是：**13 条新控制路由全部要 token，既有数据路由一个字节不改**，并且 `GET /api/session` 用 `guarded_routes` / `unguarded_routes_note` 把这件事**写在响应里**（不是藏在文档里）。若 Lead 要求数据面也上锁，正确顺序是 WP-19.2 先让前端带上 token，再单独一个 WP 收紧——那是破坏性变更，不该混在底座里。
2. **`POST /api/jobs` 等 4 个端点超出计划点名的清单** —— 推荐接受并写进 Prompt 模板。
   理由：`job_progress` 事件与"作业在跑时 health < 5 ms"这两条判据没有作业源就只能造假。新增的是 `POST /api/jobs`、`GET /api/jobs`、`GET /api/jobs/<id>`、`GET /api/session/{state,history}`（同族）。它们都在本 WP 写域内，且都不改变任何既有路由的行为。
3. **`docs/CLI.md` 与 `lib.rs` 越出白名单** —— 见 §4.2。这两处是"能编译"与"C8 门禁绿"的必要条件，且改动都是最小面；若 Lead 判定越界，替代方案只有一个：本包不注册 `edit`/`ui` 一级命令（那会直接违背本轮完成判据 #21/#22），所以推荐是"确认这两处、并把「新增一级命令须同步 docs/CLI.md」写进规则"。

### 5.2 已知残余（不是缺陷，是明确的边界）

| 项 | 说明 | 归属 |
| --- | --- | --- |
| 前端桥未接 | 现在**没有任何 GUI 客户端**订阅 `/api/session/events` 或回 `ui/ack`，所以 `aether ui camera …` 在真实产品里会得到 §2 #11 那个 504（"published to 0 connected client(s) …"）。协议侧已端到端可用（测试里的模拟客户端证明过） | **WP-19.2** |
| `steps` / `snapshot` 不进 `--live` | 故意：`steps` 是纯投影、`snapshot` 是二进制通道，转发只会加延迟 | 本 WP 的取舍，已写在 `live.rs` 注释与 `docs/CLI.md` §6.3 |
| 撤销粒度 = 源码 | 撤销恢复 `source_code` 并**重新求值**，所以撤销一个"改参数"的编辑会重跑整条链。分段缓存属于 WP-20.x 的增量求值 DAG | 已知设计，不是 bug |
| 作业队列只有 `evaluate` 一种 kind | `POST /api/jobs` 对未知 kind 显式 400 并说明"FEA/网格队列随 WP-24.1 复用这个队列" | **WP-24.1** 加 kind |
| `routes/eval.rs` 仍是空模块 | `POST /api/evaluate` 留在 `server.rs`：C1 比对的是**那条路由**的进程内/进程外答案，W4 就搬它会让最强契约依赖本波 | **WP-18.5** 搬 |
| 会话记录被强杀后残留 | `kill`/断电不跑析构函数，任何清理都做不到；所以保证放在**消费方**：`discover()` 探活失败即判 stale、删除、点名报错（`serve_zero_…` 用真强杀验证） | 已闭合 |
| Gate-S 用例 0 条 | 本 WP 不产生几何断言，无对象可判（§2.1 已声明） | 口径说明 |

### 5.3 判据没过需要停手的：无

24 条判据一次成型后没有再需要第 2 次修复的条目；过程中被自己的测试抓住并修掉的真问题是 3 个，都记在这里以免被当成"顺利"：
1. `complete_ui_command` 最初没有把 ack 镜像并入 hub，单测 `ui_command_ack_matches_by_cmd_id_and_updates_the_mirror_first` 直接红了 → 把"并入镜像"移进**同一个锁**，保证"收到回执"与"镜像是新的"不可乱序。
2. `aether --live eval` 最初掉进 `main.rs` 的 legacy 分支跑了默认 demo（"返回成功但什么都没做"）→ 补 `reorder_global_flags`，并用跨进程测试钉住。
3. `/api/mcp` 这条路能改工作区（`aether_rollback_to_feature`），但最初没有回写 hub，`GET /api/session/state` 会描述一个内核已经不持有的文档（正是本 WP 要消灭的"双重事实源"）→ 补 `sync_from_workspace`，按"源码是否真的变了"判定，只读工具不产生 generation/历史。
