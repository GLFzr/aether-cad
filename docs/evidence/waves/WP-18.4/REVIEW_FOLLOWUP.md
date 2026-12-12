# WP-18.4 增量复审（第二轮 · 独立无记忆审查代理）

- 审查对象：**`9eb2131`**（父 `f21bc3b`；第一轮审查 `f21bc3b` 之前已合并实现 `99a71d8`）
- 工作树：`G:/newcad/.worktrees/wp-18-4`，分支 `task/wp-18-4`
- 范围：`git diff f21bc3b..9eb2131` = **3 文件 / +246 −64**
  （`crates/aether-app/src/server.rs`、`crates/aether-kernel/tests/wp_18_4_shell_hardening.rs`、`docs/evidence/waves/WP-18.4/REPORT.md`）
- 越界：**无**。无 `Cargo.toml` / workspace 改动；`aether-contracts` 无 diff；未触碰 `REVIEW.md`
- 环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-4`、`OCCT_ROOT=…occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`cargo -j 1`、`RUST_TEST_THREADS=1`

**结论：可信（0 阻塞）**。P1/P2/P3 三条全部落实且可现场复现；被重写的既有用例覆盖**变宽**（12 → 20 条断言），无一条放宽；实现方对 DAG 缓存的解释**复现成立**（且与初版 0.09 ms 的记录互相印证）；`partial` / `partial_reason` 是纯新增字段，无 consumer 或契约测试被打破。

---

## 1. 被重写的既有用例：`test_evaluate_budget_ms_is_measured_and_enforced`

### 1.1 旧 → 新

| | 旧（`f21bc3b`） | 新（`9eb2131`） |
|---|---|---|
| 分支 | 3 段，public 共享一个 `backend` | 4 段，各自 `LiveAppBackend::new()` |
| 断言条数 | **12** | **20** |
| 200 | `status==200`、`budget_ms==600000`、`elapsed_ms` 是数值、`budget_exceeded==false` | 同上 + **`partial` 必须不存在** |
| 预算已花光（`TWO_STEP_SOURCE`，含 `drill_hole`） | `status != 200`、`budget_exceeded==true`、错误串含 `"request budget exceeded"` **或** `"budget"` | **`status==422`**、`budget_exceeded==true`、**`stale_state_cleared==true`**、**不得含 `snapshots`**、错误串**必须**含 `"request budget exceeded"` |
| 超预算（cold 48 孔，`budget_ms=1`） | `match`：`200`→panic；`504`→`budget_exceeded` + `error` 含 budget + `snapshots` 存在；**其它任意状态码**→`budget_exceeded` + `stale_state_cleared` | **`status==422`**、`budget_exceeded==true`、错误串含 `"request budget exceeded"` |
| 无检查点程序（纯 `box`） | 无（只在第一轮审查的临时探针里出现过） | **`status==504`**、`budget_exceeded==true`、**`partial==true`**、`partial_reason` 含 `"budget"`、`error` 含 `"budget"`、`snapshots.len()==1`、**`volume_after_mm3==400000`** |

每一处变化的方向：

- `assert_ne!(spent_status, 200)` → `assert_eq!(spent_status, 422)`：**收紧**；
- `contains("request budget exceeded") || contains("budget")` → 只接受前者：**收紧**；
- 旧的 `match tight_status { 504 => …, _ => … }` 把两条路径混在一个“任取其一”的分支里，实跑只走到 `_`（第一轮审查已指出）；新用例把两条路径拆成两个**各自钉死**的用例：422 走 48 孔冷启动、504 走无检查点程序：**收紧且不再可能“两可”通过**；
- 旧有用例**没有**计时上界/下界（只有 `elapsed_ms` 必须能解析成数值）；新用例**保留同一条**，同样没有新增时间阈值——**不存在删掉计时断言**；
- 唯一“被删掉”的文本是 `|| contains("budget")` 这个过宽的或分支（收紧），以及 `assert_ne!`（收紧）。

**判定：覆盖变宽，弱化：无。**

---

## 2. DAG 缓存解释：现场可复现

用临时集成用例（`crates/aether-app/tests/zz_review_probe_budget_cache.rs`，跑完即删，`git status` 为空）对同一请求做对照：

```text
PROBE fresh#1:      status=422 budget_exceeded=Some(true) partial=None     snapshots=None stale_state_cleared=Some(true)  elapsed_ms=1.2888
PROBE fresh#2:      status=422 budget_exceeded=Some(true) partial=None     snapshots=None stale_state_cleared=Some(true)  elapsed_ms=0.2918
PROBE shared-warm:  status=200 budget_exceeded=Some(false) partial=None    snapshots=Some(2)                          elapsed_ms=1.3893
PROBE shared-spent: status=504 budget_exceeded=Some(true) partial=Some(true) snapshots=Some(2)   elapsed_ms=0.0895
PROBE shared-box-cold: status=504 budget_exceeded=Some(true) partial=Some(true) snapshots=Some(1) elapsed_ms=0.1865
test result: ok. 1 passed; 0 failed
```

- **fresh backend + 预算已花光 + 含 `drill_hole` 的程序 → 422**（连跑两次都是 422；第二步的 box 已进 cache，`drill_hole` 仍会撞 `boolean_op` 检查点）；
- **shared backend（先做一次宽松求值把 DAG cache 预热）+ 同一程序 + 预算已花光 → 504**，`partial=true`，`snapshots=2`，**elapsed 0.0895 ms**。

`0.0895 ms` 与初版 `REPORT.md` 记的“预算已花光 → **504**（elapsed 0.09 ms）”吻合到两位有效数字：初版测到的正是**缓存命中**路径，而不是一条独立的 504 语义。**解释成立，不是编的。**

机制（代码位置，非推测）：

- 缓存实体：`IncrementalDagEvaluator { cache: HashMap<usize, CachedStepEntry> }`（`crates/aether-lang/src/evaluator.rs:284-288`），每个 backend 一个（`McpWorkspaceState.evaluator`，`crates/aether-mcp/src/tools.rs:87`）；
- 命中即 `continue`（`evaluator.rs:400-411`），**不调用** `execute_call_on_kernel`，因此 `check_request_deadline` 一次都不会执行；该检查的定义在 `brep.rs:316`，调用点 4 处：`brep.rs:2519`（`boolean_brep_fast`）、`exact_boolean.rs:1111`（`boolean_exact_brep`）、`healing.rs:720`（`apply_shell`）、`auto_kernel.rs:762`（`boolean_op`）；
- 于是“预算早已过期、但程序因缓存命中瞬间完成” → `budget_expired=true` 且无 422 → 落到 504 分支。

---

## 3. `partial` / `partial_reason`：只增不改

- 产品侧新增点仅两行（`server.rs:231-237`），只在 `exceeded` 分支写入；200 路径不带该字段，422 路径结构体是另建的（也不带）。用例已分别断言。
- 无 Rust/TS consumer 按字段清单枚举或穷尽匹配响应：
  - 响应是 `serde_json::Value`，无 struct 反序列化（`server.rs:173-213`）；
  - Workbench UI `EvaluateResponse` 用 `Partial<EvaluateResponse>` 显式挑字段（`apps/workbench-ui/src/api/endpoints.ts:153-161, 585-602`），多余字段被忽略；且 UI 从不发 `budget_ms`，永远走不到 504/`partial`；
  - CLI 把 `value` 整体透传（`crates/aether-app/src/cli/kernel.rs:264-271`），只读 `error` / `reason` / `stale_state_cleared`；
  - `docs/evidence/T15.0b_contract.md` 与 `docs/spec_contract.json` 都没有 `/api/evaluate` 响应字段枚举（前者只登记 `ConstructiveStepSnapshot` 的 D17 字段）。
- 现场：`cargo test -p aether-app` **218 passed / 0 failed**、`-p aether-kernel` **207 passed / 0 failed**，无一因新字段转红。

**判定：只增不改。**

---

## 4. P1 / P2 / P3

### P1 — REPORT 的 504/422（5 处逐条对照实测）

| # | 位置（现行 REPORT.md 行号） | 现在的表述 | 实测 | 判定 |
|---|---|---|---|---|
| 1 | §1 (d) L96-105 | 命中几何检查点 → 422（`stale_state_cleared`，无 `snapshots`）；无检查点、算完但超预算 → 504（`partial=true`+`partial_reason`+结果）；未超时 → 200 且不带 `partial` | 见 §2/§6 | ✅ |
| 2 | §2 第 12 行 L125 | 四条分支：200 / 422（0.415 ms，无 `snapshots`，`request budget exceeded`）/ 504（0.134 ms，`partial=true`，1 条快照、体积 400000）/ 冷启动 48 孔 422（9.66 ms） | 3 次连跑：200 / 422（0.42/0.42/0.93 ms）/ 504（0.133/0.134/0.253 ms，partial=true，volume=400000）/ 422（9.79/9.60/9.21 ms） | ✅ |
| 3 | §4 L195-196 | 超时返回 422（命中检查点，无可交付几何）**或** 504（无检查点、算完但超预算：`partial=true`+`partial_reason`，结果照常随附） | ✅ | ✅ |
| 4 | §5 风险 2 L220-222 | 只有命中检查点的超预算请求才 422；只有不含几何检查点的程序才走 504 | ✅ | ✅ |
| 5 | §5 处置表 L245-247 | P1/P2/P3 三条处置与上文一致 | ✅ | ✅ |

**5 处全对，无改漏、无改反。**（§1(d) 的“三态由同一用例的四条分支钉住（200 / 检查点 422 / 无检查点 504 / 48 孔冷启动 422）”与用例实际结构一致。）

### P2 — 504 确定性

`cargo test -j 1 -p aether-app --lib server::tests::test_evaluate_budget_ms_is_measured_and_enforced -- --exact --nocapture --test-threads=1` 连跑 3 次：

| 次 | 200 | 422（检查点） | 504（无检查点） | 422（48 孔） |
|---|---|---|---|---|
| 1 | elapsed 1.980 ms | 0.4222 ms | **0.1327 ms，`partial=true`，volume=400000.000** | 9.7936 ms |
| 2 | 2.016 ms | 0.4234 ms | **0.1343 ms，`partial=true`，volume=400000.000** | 9.598 ms |
| 3 | 1.891 ms | 0.931 ms | **0.2533 ms，`partial=true`，volume=400000.000** | 9.2122 ms |

**504：3/3**，且断言的是真几何：`snapshots.len()==1` + `volume_after_mm3 == 400000.000`（100×80×50 box），不是空壳（破坏性探针 A 里打印的 504 载荷含完整 6 面、12 边、`is_watertight=true` 的实体）。

### P3 — 归因与三条守护

```text
$ grep -n "ensure_shell_removed_material\|from_vec\|intern_vertex" crates/aether-kernel/src/brep.rs crates/aether-kernel/src/healing.rs
crates/aether-kernel/src/brep.rs:700:        fn from_vec(v: &Vector3<f64>) -> Result<Self, String> {
crates/aether-kernel/src/brep.rs:727:    fn intern_vertex(          (调用点 733 / 777 / 989)
crates/aether-kernel/src/healing.rs:771:    if let Some(core_polys) = build_analytic_inner_polys(…)
crates/aether-kernel/src/healing.rs:788:        return ensure_shell_removed_material(…)
crates/aether-kernel/src/healing.rs:797:        return ensure_shell_removed_material(…)
crates/aether-kernel/src/healing.rs:1142: fn ensure_shell_removed_material(
crates/aether-kernel/src/healing.rs:1292: ensure_shell_removed_material(…)
crates/aether-kernel/src/healing.rs:1119-1123: 偏移顶点有限性检查（build_analytic_inner_polys 内）
```

**三条守护全在，一条未删。** 归因表述与 R2a/R2b/R2c/R2d 及本轮 C/D 两组破坏性实验一致：

- 真根因 = `shell_signed_distance` 平面分支的符号双重取负（`healing.rs:861` 已改成 `let (_, n) = orient(n)`）；
- `from_vec` / `intern_vertex` 守卫 = **纵深防御**：关掉它的两条坐标判据后，重抽壳夹具**仍然绿**（走 `ensure_shell_removed_material` 的 `removes no material` 拒绝）——见 §5 探针 D；
- 守卫有牙：同一探针里新用例 `a_non_finite_or_out_of_range_polygon_vertex_is_refused_by_name` 直接**红**（`brep.rs:737:62`，`q.0 + dx` 的 `i64` 溢出 panic，就是基线缺陷本体）。

新用例的覆盖已核对：`−2^64` → `Err` 且文案同时含 `exceeds` 与 `weld table`；`NaN`/`±inf` → 要么被守卫拒、要么先被 `CsgPoly::area()` 丢弃，断言“不 panic 且不得水密”；不可失败入口 → 非水密替身。三层各自有断言，不是一句 `assert!(!watertight)` 敷衍。

**附带观察（非阻塞）**：符号再取反时，`re_shell_of_a_closed_shell_is_refused_instead_of_panicking` 本身**仍绿**（守卫把发散顶点变成点名的 `Err`）。这是 P3 订正后归因的必然结果，不是用例变弱；真正钉住符号回归的是 `analytic_shell_of_hollow_tube_has_constant_wall` 与超厚内腔用例的 `t=2` 可行对照（见 §5 探针 C，两个都红）。建议（非本轮要求）日后把“符号回归”显式写进 `re_shell` 的注释，避免下一个读者误以为它守住了符号。

---

## 5. 破坏性验证（4 组，全部亲手做，红 → 还原绿）

| # | 改坏的内容 | 退出码 | 失败摘要 | 还原后 |
|---|---|---|---|---|
| A | 删掉 504 分支的 `partial` / `partial_reason` 两行 | **101** | `server.rs:1369` `assertion left == right failed: a 504 must flag its payload as a partial answer`（载荷里确无 `partial`） | exit 0（1 passed） |
| B | 504 分支改回 `return (422, …)` | **101** | `server.rs:1369` `a program with no checkpoint completes past the deadline, which must be answered as a timeout with its result`（`left=422, right=504`） | exit 0 |
| C | `shell_signed_distance` 平面分支再乘回 `sign`（还原双重取负） | **101** | `analytic_shell_of_hollow_tube_has_constant_wall` 红（`analytic_shell.rs:220`）；`locally_over_thick_cavity_…` 在 `t=2` 可行对照上红（`wp_18_4_shell_hardening.rs:165`，`could not be certified`）；`re_shell` 绿但错误串为 `vertex x coordinate -92233720368547760000 mm exceeds the 1000000000000 mm … weld table`（**R2d 原样复现，−2^64**） | shell 3 passed + analytic 3 passed，exit 0 |
| D | 关掉 `from_vec` 的两条坐标判据（保留 `Result` 外壳） | **101** | `re_shell` **仍绿**（`Err: shell … removes no material … 148000.000000 mm^3`）→ 证明守卫不是该夹具的根因；新守卫用例红（`brep.rs:737:62` `i64` 溢出 panic）→ 证明新用例真的钉住守卫 | 3 passed，exit 0 |

每组都是 `git checkout -- <file>` 还原；收尾 `git status --short` **为空**、`git diff HEAD` **为空**。

---

## 6. 现场复跑

```text
cargo fmt --all -- --check                                            # exit 0
cargo clippy -j 2 -p aether-app --all-targets -- -D warnings            # exit 0
cargo clippy -j 2 -p aether-kernel --all-targets -- -D warnings         # exit 0
cargo test -j 1 -p aether-app                                           # APP_EXIT=0
cargo test -j 1 -p aether-kernel                                        # KERNEL_EXIT=0
```

| 套件 | 本轮审查计数 | 实现方声称 | 一致 |
|---|---|---|---|
| `aether-app` | **218 passed / 0 failed**（34 个 binary） | 218 | ✅ |
| `aether-kernel` | **207 passed / 0 failed**（39 个 binary） | 207 | ✅ |

（破坏性实验全部在复跑之后进行；还原后复核了 `wp_18_4_shell_hardening`、`analytic_shell`、预算用例三个 binary，均 exit 0。）

---

## 7. 结论

- 结论：**可信**；阻塞项 **0**。
- 被重写的既有用例：**覆盖变宽**（12 → 20 断言），弱化 **无**。
- DAG 缓存解释：**可复现**（shared-spent 504 / 0.0895 ms，fresh 422）。
- `partial` 字段：**只增不改**。
- P1：5 处全对；P2：3/3；P3：归因一致、3 条守护全在、新用例有牙。
- 破坏性验证：4 组，红 → 绿全部复现。
- 未触碰 `REVIEW.md`。
