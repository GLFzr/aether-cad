# WP-S1 报告（状态码与状态诚实，S01–S04）

- 分支：`task/WP-S1`（worktree `G:/newcad/.worktrees/WP-S1`）
- 基线：`0f8e5cc`（master）；测试提交 `2bab432`；修复提交 `7a680af`
- 构建：默认特性（无 `occt`，纯 Rust `HybridGeometryKernel`），`cargo test -j 1`，
  私有 `CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S1`

## 1. 做了什么（逐条对应 §4.2 WP-S1 的动作）

1. **导出端点（`POST /api/export/<kind>`）：空载荷/失败 → 非 2xx + 明确原因。**
   - 通道在调用工作区内核之前校验（未知 kind 仍 400）；导出工具的 JSON-RPC `error` → **502**
     （`Export failed: <原因>`）；`supported:false` 的显式拒绝（例如"尚未求值"）→ **409**
     （工作区自己的 `reason`）；**任何构建下** payload 为空 → **501**，原因取
     `bundle.unavailable[channel]`（IGES/HLR 需要解析 B-Rep；钣金展开图需要折弯/厚度属性）。
   - 删除了原来只在 `#[cfg(feature = "occt")]` 下生效的空载荷守卫：默认构建同样不再有
     `200 + 0 字节` 路径。
2. **`/api/evaluate`：失败 → 非 200，并清除 stale 快照。**
   - 新增 `evaluation_failure_reason()`：JSON-RPC `error`、无 `result`、或 `supported:false`
     一律视为"工作区并未持有刚提交的程序" → **422** + `{"error":"Evaluation failed: <原因>",
     "stale_state_cleared":true,"evaluation":<原 JSON-RPC 应答>}`。
   - 失败时清空 `state.snapshots`、`state.source_code`、`state.last_final_handle`、
     `state.active_step_index`：旧实体不再可导出（409）、旧二进制快照不再被服务（404）。
     随后一次成功求值可正常恢复（不会永久毒化工作区）。
3. **`/api/mcp` 未改动**：MCP 的 JSON-RPC 错误惯例（HTTP 200 + `{"jsonrpc":...,"error":...}`）
   原样保留；本 WP 只改 HTTP 端点对"失败"的表述，不改 MCP 协议语义。
4. **成功路径无回归**：普通件 `POST /api/export/stp` 仍为 200 + 15,604 字节；`/api/evaluate`
   成功仍返回 200 + snapshots；`GET /api/snapshot/:i/binary` 正常；live HTTP 探针修复前后
   成功用例的字节数完全一致（见 §3）。

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `export_igs_empty_payload_is_error` 绿 | 3 passed / 0 failed（该用例 ok） | `cargo test -j 1 -p aether-app --test wp_s1_status_honesty` | ✅ 通过 |
| 2 | `evaluate_failure_is_not_200` 绿 | 同上 | 同上 | ✅ 通过 |
| 3 | `stale_snapshot_not_exportable` 绿 | 同上 | 同上 | ✅ 通过 |
| 4 | 三条都有 proven-red（修复前红） | 修复前 `FAILED. 0 passed; 3 failed`（exit 1），逐条 panic 见 §3 | `cargo test ... -- --nocapture`（在修复前代码 `0f8e5cc` + 测试提交 `2bab432` 上） | ✅ 通过 |
| 5 | `cargo test -j 1 -p aether-app` 全绿 | 14 个测试目标：**51 passed / 0 failed / 0 ignored**，141 s（48 个既有 + 3 个新增） | `cargo test -j 1 -p aether-app` | ✅ 通过 |
| 6 | 既有测试一个不少、期望值未改 | `git diff 0f8e5cc..HEAD` 仅 `server.rs` + 新增测试文件；既有测试文件 0 处修改 | `git diff --stat 0f8e5cc..HEAD` | ✅ 通过 |
| 7 | 成功路径不回归（200 + 正确字节） | `export_stp` = 200 / 15,604 B；恢复后 = 200 / 25,975 B；与修复前完全相同 | live HTTP 探针（§3）+ 测试 | ✅ 通过 |

## 3. proven-red

修复前的判定方式：测试提交 `2bab432` 只加
`crates/aether-app/tests/wp_s1_status_honesty.rs`，生产代码仍是基线 `0f8e5cc`。

```
cargo test -j 1 -p aether-app --test wp_s1_status_honesty -- --nocapture
exit code = 1   →   test result: FAILED. 0 passed; 3 failed
```

| 用例 | 修复前输出摘要 |
|---|---|
| `export_igs_empty_payload_is_error` | `POST /api/export/igs with no evaluated solid must be a 4xx/5xx refusal, got 200 with 0 bytes` |
| `evaluate_failure_is_not_200` | `POST /api/evaluate with a source that does not parse must be a 4xx/5xx refusal, got 200 with 244 bytes: {"evaluation":{"error":{"code":-32000,...` |
| `stale_snapshot_not_exportable` | 先记录 seed 状态 `STEP 26019 bytes, snapshot0 1600 bytes`；失败求值返回 `200`（100,594 B）；随后 `STEP export after a failed evaluation must be a refusal, got 200 with 26019 bytes (the stale solid is still exportable)` |

独立复现（真实 HTTP 服务、master 预编译二进制 `target/debug/aether-app.exe --serve 7991`，
基线 `0f8e5cc`）：
`export_igs` = 200/0 B；`evaluate`(非法源) = 200/6,015 B（内含 JSON-RPC error）；
失败后 `export_stp` = 200/15,604 B（旧件）、`snapshot/0/binary` = 200/1,600 B（旧网格）。
修复后同一探针对应 501/142 B、422/407 B、409/68 B、404/30 B；成功对照用例字节数不变。
原始记录：`docs/evidence/waves/WP-S1/proven_red.json`、
`test_run_before_fix.log`、`test_run_after_fix.log`、`live_http_before_fix.json`、
`live_http_after_fix.json`。

## 4. 影响面

- 改动文件（相对 `0f8e5cc`）：
  - `crates/aether-app/src/server.rs`（+98 / −43）：导出端点、`/api/evaluate`、
    `evaluation_failure_reason()` 辅助函数、HTTP 状态文本表新增 422/502。
  - `crates/aether-app/tests/wp_s1_status_honesty.rs`（新增，3 个负向控制）。
  - `docs/evidence/waves/WP-S1/**`（proven-red 与报告，新增）。
- **既有测试：0 处修改**（未放宽断言、未删测试、未改容差、未加 ignore）。
- **契约：未触碰**（`aether-contracts`、`docs/evidence/T15.0b_contract.md` 均未改）。
- 行为变化清单（均为本 WP 目标内的"把谎言改成拒绝"）：
  - `POST /api/export/igs`（普通件，无 NURBS 面）：200+0 B → **501 + 原因**；
  - `POST /api/export/dxf`（钣金展开图恒不可用）：200+0 B → **501 + 原因**；
  - 未求值时的任意导出：200+0 B → **409 + 原因**；
  - `/api/evaluate` 失败：200 → **422 + 原因**，并清空旧快照/旧句柄/旧源码；
  - `/api/mcp`：**未变**。
- 既有无测试依赖上述被修正的旧行为（全量测试 51/51 通过即为证据）。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **Gate-S 用例未产出**：§3 要求 `cases/WP-S1_*.json`，但 Gate-S 仪器是 WP0.2 的交付物，
   基线 `0f8e5cc` 中不存在；且本 WP 的 write scope 不含 `cases/`。三条负向测试已覆盖同等
   证据，Gate-S 用例建议由 Lead 在合并后用仪器补跑（或由 WP0.2 代理生成）。
2. **只验证了默认构建**：`--features occt` 未在本 WP 运行（需要 OCCT 工具链，且不属于完成
   判据）。原 OCCT 分支的 501 逻辑已被"任何构建下空载荷 → 501"取代，语义保持一致
   （`occt_mcp_smoke.rs` 的 `501 + reason 含 analytic` 断言仍然成立）；建议 Lead 门禁顺带跑
   一次 occt 构建确认。
3. **`dxf` 导出行为变化**（200+0 B → 501）：前端若依赖"空 dxf"需要适配；仓库内无测试依赖
   该行为。请 Lead 确认是否接受。
4. **播种实验结论**（详见 `build_seed_experiment.md`）：robocopy 播种 36 s；
   `cargo test -p aether-app --no-run` 145 s，只重编 9 个 workspace crate，第三方依赖全部
   复用。即：播种有效但不能省掉 worktree 路径导致的 workspace crate 重编。建议保留播种。
5. 无阻塞项。
