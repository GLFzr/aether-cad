# WP-S1 独立审查报告（状态码与状态诚实 S01–S04）

- 审查对象：分支 `task/WP-S1`（worktree `G:/newcad/.worktrees/WP-S1`，HEAD `713015e`，基线 master `0f8e5cc`）
- 审查方式：无项目历史记忆的独立审查；只读代码/跑测试/做破坏性回滚，不改代码、不修测试、不提交。
  所有命令均在 `docs/NEXT_ROUND_PLAN_V3.md` 指定环境（默认特性、`-j 1`、私有
  `CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S1`）下复跑；日志原始输出在
  `G:/newcad/target/tmp/rev_*.log`（仓外）。
- 审查目标：只审 MR 声称的三条判据 `export_igs_empty_payload_is_error`、
  `evaluate_failure_is_not_200`、`stale_snapshot_not_exportable`，以及根因、越界、放宽断言、
  静默降级、`/api/mcp` 惯例、成功路径回归、dxf 501 副作用。

---

## ① 判定

**可信（无阻塞项）。**

三条判据全部独立复跑通过；**破坏性回滚后三条测试全部变红**（0 passed / 3 failed），恢复后变绿；
改动命中的是 HTTP 适配层的根因（不是给测试加特判）；未放宽/删除/跳过任何既有测试；未越界；
`/api/mcp` 的 JSON-RPC 惯例逐字节未变；成功路径（STEP/快照）逐字节未变。

合并后待办（非阻塞，不构成"有条件"）：
1. V3 §3 四件套第 4 件（Gate-S 用例 `cases/WP-S1_*.json`）缺失——基线 `0f8e5cc` 无 Gate-S 仪器
   （WP0.2 未落地），WP-S1 写范围也不含 `cases/`；REPORT §5.1 已如实披露。需 Lead 在 WP0.2
   仪器就绪后补跑。
2. `POST /api/export/dxf` 从 `200+0B` 变为恒 `501`（用户可见行为变化，REPORT §5.3 已主动上报）。
   经核查**不是误报**：后端两种构建下该通道本来就不可能非空（见④-P2），需产品口径确认。

---

## ② 逐条判据复跑结果

环境：`cd /g/newcad/.worktrees/WP-S1`；`PATH`/`TMP`/`TEMP`/`CARGO_TARGET_DIR`/`OCCT_ROOT`
照任务书设置；HEAD `713015e`，默认特性（无 `occt`）。

| # | 判据（V3 §4.2） | 命令 | 实测输出 | 结论 |
|---|---|---|---|---|
| 1 | `export_igs_empty_payload_is_error` | `cargo test -j 1 -p aether-app --test wp_s1_status_honesty -- --nocapture` | `test export_igs_empty_payload_is_error ... ok`；`test result: ok. 3 passed; 0 failed; 0 ignored`；exit 0 | ✅ 通过 |
| 2 | `evaluate_failure_is_not_200` | 同上 | `test evaluate_failure_is_not_200 ... ok`；同一 3/3 | ✅ 通过 |
| 3 | `stale_snapshot_not_exportable` | 同上 | `test stale_snapshot_not_exportable ... ok`；同一 3/3 | ✅ 通过 |
| 4 | 全量默认套件不回归 | `cargo test -j 1 -p aether-app` | 14 个测试目标，**51 passed / 0 failed / 0 ignored**，exit 0，约 132 s | ✅ 通过 |

**"51 passed" 属实**，且可对上账：master `#[test]` 共 60 个、HEAD 63 个（+3 新增）；其中 12 个是
`#![cfg(feature="occt")]` 文件级门控、默认构建不编译（`export_roundtrip_gate` 3 +
`occt_capability_eval` 7 + `occt_mcp_smoke` 2），63−12 = 51 = 48 既有 + 3 新增，与 REPORT §2 一致。

**独立 live HTTP 复验**（我自己写探针，非作者脚本；POST/GET 真实 TCP，端口 7995，HEAD 二进
`target/wt/WP-S1/debug/aether-app.exe`）：

| 用例 | 状态 | 字节 | 结论 |
|---|---|---|---|
| `POST /api/export/igs`（未求值） | 409 | 68 | 非 2xx + 原因 ✅ |
| `POST /api/export/igs`（已求值 box，空 IGES） | 501 | 142 | 非 2xx，原因点名 NURBS ✅ |
| `POST /api/export/dxf`（已求值 box） | 501 | 136 | 非 2xx，原因点名钣金属性缺失 |
| `POST /api/export/未知kind` | 400 | 31 | 客户端错误 ✅ |
| `POST /api/evaluate`（语法错误源） | 422 | 407 | `{"error":"Evaluation failed: …","stale_state_cleared":true,…}` ✅ |
| `POST /api/export/stp`（失败求值之后） | 409 | 68 | 旧件不可导出 ✅ |
| `GET /api/snapshot/0/binary`（失败求值之后） | 404 | 30 | 旧网格不再被服务 ✅ |
| 成功路径：evaluate / stp / 快照 / 恢复后 stp | 200 / 200 / 200 / 200 | 6134 / 15604 / 1600 / 25975 | 200 + 正确字节 ✅ |
| `/api/mcp` 三类（坏源、未知方法、tools/list） | 200 | 198 / 94 / 8037 | HTTP 200 + JSON-RPC `error`（惯例未改）✅ |

"工具错误 → 502" 一类无公开方式触发（见⑤，仅代码审读）。

---

## ③ 破坏性验证记录

**回滚哪个 hunk**：把 `crates/aether-app/src/server.rs` 整个替换为基线 `0f8e5cc` 的版本
（`git show master:…`，blob `e891e06b…`，与基线逐字节相同；即修复提交 `7a680af` 的全部生产
代码 hunk），测试文件保持 HEAD 版本——精确复现"测试提交 `2bab432` + 基线生产代码"。

```text
# 回滚后
cargo test -j 1 -p aether-app --test wp_s1_status_honesty -- --nocapture
cargo_exit=101
test result: FAILED. 0 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out
  export_igs_empty_payload_is_error  panicked at tests\wp_s1_status_honesty.rs:45: got 200 with 0 bytes
  evaluate_failure_is_not_200        panicked at tests\wp_s1_status_honesty.rs:45: got 200 with 244 bytes: {"evaluation":{"error":{"code":-32000,…
  stale_snapshot_not_exportable      panicked at tests\wp_s1_status_honesty.rs:200: STEP export after a failed evaluation must be a refusal, got 200 with 26019 bytes
```

**恢复**：`git checkout -- crates/aether-app/src/server.rs` → blob `a851d78e…`（=HEAD，未动 index），
`git status --porcelain` 为空。

```text
cargo test -j 1 -p aether-app --test wp_s1_status_honesty
cargo_exit=0
test result: ok. 3 passed; 0 failed; 0 ignored
```

→ 三条测试对修复敏感（红后绿），不是恒真/空断言测试。回滚后未留任何工作区改动（已用
`git status` + `git hash-object` 双查）。

---

## ④ 问题清单（按严重度；文件:行号）

以下均为非阻塞；**无阻塞项**。

- **P2 / 需产品确认（非缺陷）**：`POST /api/export/dxf`（语义 = 钣金展开图）从 `200+0B` 变为恒
  `501`。证据：`crates/aether-app/src/server.rs:209` 把 `dxf` 映射到 `sheetmetal_dxf`；而
  `crates/aether-mcp/src/tools.rs:1781-1785` 在**两种构建**下都把该通道写进 `unavailable`，
  `tools.rs:1878` 恒为 `Value::Null`。即后端从来不存在"合法的非空 dxf"，旧 `200+0B` 是 100% 假成功，
  新 `501 + 原因`（`server.rs:268-274`）不是误报。前端 `apps/workbench-ui/src/api/backendClient.ts:29,
  219-221,334-352` 暴露 `dxf` 类型，`backendClient.ts:243-254` 对非 2xx 抛 `BackendError`，
  `apps/workbench-ui/src/store/cadStore.ts:616-639` 捕获并置 `lastError`；仓库内无测试依赖旧行为
  （唯一的"sheetmetal dxf"测试 `crates/aether-app/tests/industrial_stp_export_verification.rs:192-224`
  直接调用 `SheetMetalFlatPattern::export_to_laser_dxf`，不经 HTTP）。风险仅是 UI/文档对新错误
  的呈现，需 Lead/产品拍板措辞。

- **P3 / 交付完整性**：V3 §3 四件套第 4 件缺失——`cases/WP-S1_*.json` 不存在（HEAD 无 `cases/`；
  基线 `0f8e5cc` 无 `tools/gate_s/`，`git ls-tree` 已验）。REPORT §5.1 已披露且写范围不含
  `cases/`，属 WP0.2 未落地导致，非本 MR 可交付项；Lead 合并后补跑 Gate-S 即可。

- **P3 / 测试强度**：`crates/aether-app/tests/wp_s1_status_honesty.rs:43-65` 的 `assert_refusal` 只要求
  `400..=599`，未钉死 422/409/501/502。与 V3 判据措辞（"非 2xx + 原因"）一致，但未来若退化为
  500 也会绿。建议后续收紧，不阻断本次。

- **P4 / 无碍**：REPORT §4/§7 "成功用例字节数完全一致" 对 `/api/evaluate` 的 JSON 不精确：响应里
  `execution_time_ms` 是浮点，序列化长度随机抖动 ±13 B（实测基线二进制 6147 vs 修复后 6134，
  逐字段 diff 仅该字段；作者 before/after 的 100717 vs 100718 同源）。**稳定载荷** STEP
  15604/25975、快照 1600 与基线二进制 `cmp` 逐字节相同。结论不受影响。

- **P4 / 无碍**：stale 清理只清 4 个字段（`server.rs:74-77`：snapshots/source_code/
  last_final_handle/active_step_index），未清 `spatial_anchors`/`git_branches`
  （`crates/aether-mcp/src/tools.rs:70-81` 的持久数据，与"当前几何"无关），本判据不要求；可留
  后续 S 类包统一处理。

- **P4 / 观察**：失败求值现在也会清空工作区（`source_code:""` 时 `apply_code_patch` 返回
  `supported:false`，`crates/aether-mcp/src/tools.rs:583-588`，同样走 422 + 清 stale）。语义自洽
  （"没求出程序"），但属行为变化；无既有测试依赖旧行为。

### 根因定位（命中根因，不是特判）

- 基线 `/api/evaluate`：`server.rs`（0f8e5cc）:58-66 取回 JSON-RPC 应答后**从不检查**，
  :96 无条件 `(200, …)`，并把旧 `state.snapshots` 一起回传（:84-95）。而 MCP 层把求值失败
  如实包成 JSON-RPC `error`（`crates/aether-mcp/src/server.rs:80-91`）。
- 基线 `/api/export/*`：`server.rs`（0f8e5cc）:209-227 用 `bundle[channel].as_str().unwrap_or("")`
  把"通道缺失/不可用"吞成空串；空载荷守卫被 `#[cfg(feature = "occt")]`（:232-252）包住，默认
  构建直接落到 :253 `200`；且该守卫的 key 表不含 `dxf`。
- 工具侧本来诚实：`crates/aether-mcp/src/honesty.rs:36-56,76-90`（`tool_ok`/`tool_unsupported` 信封）、
  `crates/aether-mcp/src/tools.rs:399-414`（未求值→显式拒绝）、`1734-1901`（导出 bundle 自带
  `unavailable` 原因；IGES 空= Null 而非 ""，:1801-1806；sheetmetal_dxf 恒 Null，:1878）。
  **根因在 HTTP 适配层丢信封，不在内核/MCP。**
- 修复正是补这一层：`server.rs`（HEAD）:73-84 所有失败类（error/无 result/supported:false）
  → 422 + 清 stale；:204-214 先校验通道；:238-245 工具 error→502；:246-253 无 result→502；
  :254-262 显式拒绝→409；:263-274 空载荷→任何构建 501 + 内核原因；:275 成功路径原样；
  :310-339 判定 helper。测试走公开 `dispatch_http`（`tests/wp_s1_status_honesty.rs:74`），与
  TCP 入口共用同一函数（`server.rs:488`），因此不是测试私有特判。

### 额外检查结论

- **未放宽断言/删测试/ignore**：`git diff master...HEAD --numstat` 仅 `server.rs` +98/−43、
  新测试 +264、evidence 文档 +404；既有测试文件 0 修改；`#[test]` 60→63（+3）；diff 中无
  `#[ignore]`/`allow(dead_code)` 新增（仅 REPORT 正文提到"0 ignored"）。
- **未越界**：改动只落 `crates/aether-app/src/server.rs`、`crates/aether-app/tests/` 新文件、
  `docs/evidence/waves/WP-S1/`；未动契约（`aether-contracts`、`T15.0b_contract.md` 均无 diff）。
- **`/api/mcp` 未误改**：`git diff -U0` 的 hunk 全部避开 `/api/mcp` 分支；基线二进制与修复后
  二进制对同一 `/api/mcp` 请求的响应**逐字节相同**（198/94/8037 B），JSON-RPC 惯例保留。
- **无新静默降级**：改动方向全是"假成功 → 显式拒绝"；成功路径 200 + 正确字节（live 探针 +
  全量套件里的 golden/导出断言均过）。
- **两个后端**：`cargo check -p aether-app --features occt` exit 0；并实跑了门控用例
  `cargo test --features occt --test occt_mcp_smoke occt_mode_reports_analytic_only_export_channels_as_explicit_errors`
  → 1 passed（`hlr_svg`/`hlr_dxf`/`igs` 均 501 且原因含 "analytic"），与 REPORT §5.2 的静态判断一致。

---

## ⑤ 无法验证处（明确标注"未验证"）

1. **Gate-S 四件套第 4 件**：`cases/WP-S1_*.json` 与 Gate-S 的
   pass/refused/lie/unknown 四数——仪器不在基线提交（`tools/gate_s/` 仅在主树未跟踪目录出现，
   WP0.2 未落地），**未验证/未跑**。
2. **`/api/export` 的 502（工具错误）分支**：公开 API 无法让导出工具自身返回 `Err`，
   仅代码审读，**未运行时验证**。
3. **前端 workbench-ui 测试**（npm 环境不在本审查范围）：只审读了调用链
   （`backendClient.ts` / `cadStore.ts`），前端测试套件**未跑**。
4. 作者 live 探针脚本（`G:/newcad/target/wt/wp-s1-live-probe.py`，仓外）未入 MR；我用独立脚本
   复验，状态码与作者记录一致，字节数因 `execution_time_ms` 抖动只做稳定载荷的 `cmp` 对照。
5. `--features occt` 下其余能力用例未跑（只跑了与本次改动直接相关的导出通道用例 + 编译检查）。
