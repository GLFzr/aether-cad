# WP-K11 独立审查报告（N 元布尔 + 性能 M20）

> 审查代理：`rev-k11`（无项目历史记忆）。只读审查，不改代码/测试/不提交；仅新增本文件。
> 对象：分支 `task/WP-K11`，worktree `G:/newcad/.worktrees/WP-K11`，tip `60d4337`（已在 `6c7cda2` 合并 master `ce63ed1`）。
> 基线：plan 要求 `master ce63ed1`；本机主树 master 已前进到 `60db96a`（不含 WP-K11 分支，含 WP-D4），
> 因此 **before 对照** 用主树预编译的 `target/debug/aether-app.exe`（master `60db96a`，default 构建）。
> 环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K11`、`RUST_TEST_THREADS=1`、`cargo -j 1`、同机（Windows/MSYS2，debug）。
> 所有复跑原始日志：`target/tmp/rev-k11-*.log`（本机）。

---

## 1. 判定

**有条件可信（conditional trust）。**

- **没有发现"放宽断言 / 删测试 / 改容差 / 绕过 exact 路径 / 降精度换速度 / 删数据"的证据。** 三条判据我全部
  独立复跑通过，破坏性验证证明测试确实在测它们声称测的东西；两条关键性能数字用主树 master 预编译二进制
  独立复现（82.9 s / 14.0 s vs 声称 80.1 s / 13.9 s）。
- **阻塞项 = 1（C0，必须修才能过 Lead 的 analytic 门禁）**：新验收测试文件
  `crates/aether-app/tests/wp_k11_nary_boolean.rs` **没有 `#![cfg(feature = "occt")]`**，却无条件
  `use aether_kernel::auto_kernel::AutoKernel`，而 `auto_kernel` 模块被 `crates/aether-kernel/src/lib.rs:1`
  的 `#[cfg(feature = "occt")]` 门控。于是 Lead 既定的 analytic 门禁
  `cargo test -p aether-app -p aether-kernel -p aether-lang -p aether-mcp --no-default-features`
  （`docs/evidence/waves/LEAD_DECISIONS.md:159`）在 `--no-run` 阶段就 **编译失败 E0432**
  （`could not find auto_kernel in aether_kernel`）。同目录既有 occt 专用测试都有文件级 gate
  （如 `export_roundtrip_gate.rs:1`、`occt_capability_eval.rs:1`），本文件漏了。修法：加一行
  `#![cfg(feature = "occt")]`（analytic 构建下 4 条测试不参与，与既有约定一致），或把 3 条核心判据改用
  `HybridGeometryKernel`（两构建都可用）使 analytic 套件也能测。
- **另有 1 条必须由 Lead 决策的结项范围条件（C1）**：M20 原审计模型族（`cylinder` + `pattern_circular`）
  被替换成 `box` + `linear_pattern`；替换本身有正当理由（S07 拒绝 48 孔 circular），但**同一 disc 家族在 S07
  允许的上限 32 孔仍要 6.67 s > 2 s**（master 21.52 s），而替换后的 Gate-S 用例与验收测试都不会暴露这一点。
  若 Lead 认为 M20 的目标就是原审计的 disc/circular 家族，则本 WP 只能算"部分达标"，不能按 `resolved` 结项。
  若接受"重定范围为平面帽体（planar-capped bodies）"，则判据成立，但必须在 register/REPORT 写明。
- **另有 4 条非阻塞问题**（C2–C5，见 §5）：pattern 步 `ghost_tool_mesh` 静默消失且未披露；
  Gate-S 替换用例把 build 列从 `analytic` 改成 `default` 且 draft 引用了不存在的文件名；
  REPORT 对真因 A 的归因表述过强；测试夹具注释与冻结模型 `s16_box29.aether` 不是同一个模型。

**条件清单（C0 阻塞合并门禁；C1 必须 Lead 决策结项口径；C2–C5 建议合并前修）**

| 条件 | 内容 | 是否阻塞合并/结项 |
|---|---|---|
| **C0** | `wp_k11_nary_boolean.rs` 缺 `#![cfg(feature = "occt")]` → analytic 门禁编译失败 E0432 | **阻塞合并（1 行修复）** |
| **C1** | M20 判据模型族：接受"平面帽体"重定范围并记录 disc/circular 仍 6.67 s@32 孔；或另开 WP 扩 fast-path 到外圆柱 base | **阻塞 M20 结项口径**（不阻塞代码合入） |
| C2 | 披露或修复 N 元批量路径丢失 pattern 步 `ghost_tool_mesh` 的行为变化（`tessellator.rs:400`） | 否 |
| C3 | Gate-S 替换用例改回 `build:"analytic"`/`"both"`；修正 draft 引用的记录文件名（`cases/wp_k11_perf.json:2,8`） | 否（随 Gate-S 合并前修） |
| C4 | 修正 REPORT §1.2 对真因 A 的归因表述；修正测试夹具注释（`wp_k11_nary_boolean.rs:27`） | 否 |
| C5 | `is_cylinder_inside_box_faces` 注释"widened"实为收窄；REPORT 末尾 tip 哈希与 clippy 声明（未复跑） | 否 |

---

## 2. 判据复跑表

### 2.1 验收测试（tip `60d4337`，default 构建 = 产品默认含 occt feature）

命令（环境见文首）：

```
cargo test -j 1 -p aether-app --test wp_k11_nary_boolean -- --nocapture --test-threads=1
```

| # | 判据 | 阈值 | 我的实测（独立） | 作者报告 | 结论 |
|---|---|---|---|---|---|
| 1 | `forty_eight_holes_under_2s` | ≤ 2.0 s | **0.511 s**（恢复后复跑 0.525 s；单次 runs=[0.5111241]） | 0.501 s | **PASS** |
| 2 | `twenty_nine_step_chain_under_2s` | ≤ 2.0 s | **1.418 s**（恢复后 1.396 s） | 1.380 s | **PASS** |
| 3 | `evaluate_response_under_5mb`（默认响应字节） | ≤ 5,242,880 B | **496,164 B**（恢复后 496,151 B），`mesh_included=false`，29 snapshots | 496,171 B | **PASS** |
| 4 | `nary_boolean_volume_matches_sequential_subtract` | rel ≤ 1e-6 | 两条路径均 **813150.444078 mm³ / 54 面**，打印 rel = 0.0 | rel 0.0 | **PASS** |
| 5 | `cargo test -j 1 -p aether-kernel -p aether-app` | 全绿 | **251 passed / 0 failed / 0 ignored**，49 个 test binary（3 unittests + 44 integration + 2 doc-tests），RC=0 | 251 | **PASS** |
| 6 | `cargo fmt --all -- --check` | exit 0 | **exit 0** | exit 0 | **PASS** |
| 7 | `cargo clippy -j 1 --workspace --all-targets -- -D warnings` | exit 0 | **未复跑**（仅作者声明） | exit 0 | 未验证 |
| 8 | **analytic 门禁**：`cargo test -j 1 -p aether-app --no-default-features --test wp_k11_nary_boolean -- --nocapture --test-threads=1` | 能编译并跑 | **编译 FAILED（RC=101）**：`error[E0432]: unresolved import aether_kernel::auto_kernel` at `tests/wp_k11_nary_boolean.rs:23`（`auto_kernel` gated behind `occt`，`crates/aether-kernel/src/lib.rs:1-2`） | 作者未测 | **FAIL（阻塞 C0）** |

> 注：验收测试的计时口径是"小模型 warm-up + 全新 kernel/evaluator 冷重建；首跑 >2 s 才重测 2 次取最好"。
> 这套口径对 before/after 是同一套（proven-red 用同一测试文件），且我用产品 HTTP 端到端独立验证了前后量级（见 2.2），
> 因此不构成口径作弊；但 29 步判据余量只有约 30%（1.40/2.0），重载机器仍有抖动风险（作者 REPORT §5.5 已披露）。

### 2.2 端到端 HTTP before/after（我独立测，同机、同模型、default 构建）

before = 主树 master `60db96a` 预编译二进制（不含本分支）；after = worktree tip `60d4337` 二进制。
每个 before/after 数字都是"先投一个小模型冲掉 DAG cache、再冷重建"（HTTP `POST /api/evaluate`）。

| 模型 | master before（s / 响应字节） | WP-K11 after（s / 响应字节） | 加速 | 备注 |
|---|---|---|---|---|
| 48 孔 plate `linear_pattern 12×4`（验收测试同款） | **82.92 s / 2,319,155 B** | **0.568 s / 2,194,299 B** | 146× | 48 孔默认仍带网格（2.19 MB < 4 MB 估算阈值） |
| 29 步链（验收测试内生成款，7×4 孔） | **14.04 s / 22,062,641 B** | **1.410 s / 496,222 B** | 10× | 默认省略网格（披露 false） |
| 29 步链（冻结模型 `docs/evidence/deep_test/models/s16_box29.aether`，Gate-S 用例用） | **14.36 s / 22,187,017 B** | **1.371 s / 495,205 B** | 10.5× | 与作者 13.927 s / 22,187,064 B、1.324 s / 495,168 B 同量级 |
| **disc（原 M20 审计族）`pattern_circular(32)`**（S07 上限） | **21.52 s / 1,923,885 B** | **6.67 s / 1,738,000 B** | 3.2× | **after 仍 >2 s（见 C1）** |
| disc `pattern_circular(16)` | 2.00 s / 1,109,118 B | 1.13 s / 979,132 B | 1.8× | — |
| disc `pattern_circular(6)` | 0.231 s / 619,156 B | 0.173 s / 505,710 B | — | 小模型无回归 |
| plate `pattern_circular(32)`（平面帽体） | 19.43 s / 1,665,002 B | 0.329 s / 1,496,272 B | 59× | 证明 circular 本身不是慢的原因，**disc 的外圆柱面**才是 |

**方法学核对**：
- 同机、同模型文件、同 debug 构建 profile；before/after 都是完整冷重建（cache 已被小模型冲掉）；
- 无多线程偷换：diff 中无 rayon/`thread::spawn`/并行化改动，计时全程单线程；
- 作者声称的 before 数字（80.1 s / 14.08 s / 22,062,649 B）与我用 60db96a 二进制测得（82.9 s / 14.04 s / 22,062,641 B）
  差异 ≤3%，属机器抖动，**数字可信**（`proven_red.json` 与 `REPORT.md` 内部也一致）。
- 局限：我无法验证作者当时的 before 二进制确实构建自 `bca6b0b`/`b2cd361`（原始日志在作者机器 `target/tmp/`），
  只能用"更晚的、不含 WP-K11 的 master 二进制"复现。见 §6。

### 2.3 精度 / 表示 / 几何（有没有为提速改变几何？）

| 检查 | master | WP-K11 tip | 结论 |
|---|---|---|---|
| 29 步链快照 representation（29 条） | `ANALYTIC_EXACT` ×29，degraded=false | `ANALYTIC_EXACT` ×29，degraded=false | **无 FACETED 降级** |
| 29 步链最终体积 | 1,460,415.932564769 mm³ | 1,460,415.932564766 mm³（rel ≈ 1.8e-15） | 不变 |
| 29 步链最终面数 / 最终网格顶点数 | 34 面 / 41,436 floats | 34 面 / 41,436 floats（`/api/snapshot/28/binary` verts=13812→×3） | 不变 |
| 48 孔 plate 最终体积 / 面数 | 813,150.444078461 mm³ / 54 面 | 813,150.444078463 mm³ / 54 面（rel ≈ 2e-15） | 不变 |
| 48 孔 plate 网格 positions 数 | 70,956 | 70,956（默认仍带网格） | 不变 |
| 体积 vs 闭式解 | — | 48 孔 rel ≈ 1.8e-14；29 步 rel ≈ 1.8e-15 | 达标 |
| 是否新增 FACETED / degraded / 降采样 | — | 否（exact B-Rep 保持 `Some`；tessellation 用交付弦差容差，仍按 A06/A07 报 facet report） | 否 |

> 逐三角形数值在 master 与 tip 之间不完全相同（master 走 BSP+coalesce 后三角化，tip 直接 exact 三角化；
> 三角形数/顶点数/体积/水密性一致）。REPORT §4 已知行为变化第 2 条已披露"三角形数量可能变化"，
> 属表示层可接受变化，不是降精度。

### 2.4 响应 496 KB 的真实性（"不是删数据"）

我直接对 tip 二进制做 HTTP 验证：

| 请求 | 结果 |
|---|---|
| `POST /api/evaluate`（29 步链，默认，无 include_mesh） | 200，**496,222 B**，`mesh_included=false`，`mesh_omitted_reason` + `mesh_hint` 均存在 |
| `POST /api/evaluate`（同模型，`include_mesh: true`） | 200，**19,459,125 B**（全量网格仍可返回；D2 破坏性验证中亦复现 19,459,034 B） |
| `GET /api/snapshot/28/binary`（同一会话内） | 200，**478,128 B**，magic `AETH`，4604 三角形（verts=13812），ghost=1 |
| `POST /api/evaluate`（48 孔 plate，默认） | 200，2,194,299 B，`mesh_included=true`（普通零件默认仍带网格，`server.rs:113`） |

结论：**496 KB 来自"估算网格 JSON >4 MB 且调用方未显式要求"时的自动省略 + 显式披露**，不是删数据；
`include_mesh:true` 与 per-step binary 通道都仍在（`server.rs:100-149,224-236`，`commands.rs:42-49,51-96`）。
wire 上实际断言在 `wp_k11_nary_boolean.rs:205-222`（大小 + `mesh_included==false` + hint 含 `/api/snapshot/`），
我 D2 破坏性验证已证明这些断言有效。

---

## 3. 破坏性验证记录

| # | 回滚/篡改的 hunk | 结果 | 恢复后 |
|---|---|---|---|
| ① | `crates/aether-app/tests/wp_k11_nary_boolean.rs:129`：48 孔阈值 `2.0` → `0.1` | `forty_eight_holes_under_2s` **FAILED**，RC=101：`panicked at ...:129: 48 holes must rebuild in <= 2 s ..., measured 0.529 s` | `git checkout` 恢复 → 0.525 s **PASS** |
| ② | `crates/aether-app/src/server.rs:111`：`let auto_omitted = requested_include_mesh.is_none() && ...` → `let auto_omitted = false && ...`（强制默认带网格） | `evaluate_response_under_5mb` **FAILED**，RC=101：`default body = 19,459,034 bytes`（>5 MB，命中 `:205` 字节断言） | 恢复 → 496,151 B **PASS** |
| ③ | `crates/aether-kernel/src/exact_boolean.rs:1766,1782`：`orientation: !ori_bot` → `true`、`orientation: !ori_top` → `false`（即 master 的硬编码方向，回退非流形修复） | `forty_eight_holes_under_2s` **FAILED**，RC=101：`runs=[32.9584647, 32.9269235, 32.961774] best=32.927 s`（阈值 2 s）；同状态下 HTTP 29 步链 **7.83 s**（tip 1.41 s） | 恢复 → 0.525 s **PASS**；全量 4 条验收测试重跑 4/4 PASS |

补充证据（根因定位）：
- **master 侧**（`AETHER_TRACE_EXACT=1` 的 master 二进制，29 步链）：29 个 drill 步全部呈现
  `E`（`subtract_cyl_from_box: Ok` = 直接 exact 修剪算出结果）→ `B`（`[exact-first] ... -> coalesce OK`
  = 结果被拒后回退 BSP + 重归因），即 **29/29 每一步 exact 结果都被拒绝并回退**；
  这与 REPORT 真因 A 的结论（exact 钻孔结果非流形 → 回退 BSP，~0.5 s/刀）方向一致。
- **tip 侧**（`AETHER_TRACE_EXACT=1`，disc `pattern_circular(32)`）：32 个 tool **0 次**直接修剪，
  32 次 `analytic_coalesce` → 6.67 s。原因是 base 有一圈 `same_sense == true` 的**外圆柱面**，
  被 `exact_boolean.rs:1248` 的 `if face.same_sense || ... { return false; }` 挡掉（见 C1）。
- **tip 侧**（正常 29 步链 1.37–1.42 s）无需回退；48 孔 plate 批量折叠一次三角化，0.52–0.57 s。

**结论**：#1 证明时间断言真的在测时间；#2 证明 5 MB 断言真的在测响应体积、且加速/缩容来自被验证的那个特性；
#3 证明非流形方向修复是性能改善的必要条件（回退后两条性能判据都红），不是"绕过 exact 路径"。

---

## 4. 代码审查：真因、N 元、诚实性

### 4.1 非流形根因修复是真修（不是绕过 exact / 降精度）

`crates/aether-kernel/src/exact_boolean.rs:1766,1782`：
圆柱侧壁 face 与上/下平面 face 共享同一圈边，闭合流形要求两个 face 以**相反方向**遍历该边；
master 硬编码 `orientation: true/false`，与平面环的 `inner_ori` 同向，导致 `validate_closed_manifold`
（`exact_brep.rs:1032-1130`，要求每条边 fwd==rev==1）拒绝结果；修复引入 `ori_bot`/`ori_top` 并取 `!ori`。
- 这是拓扑正确性修复，不是把 exact 路径关掉、不是放宽容差、不是改用 BSP 近似。
- 验证：回退这 2 行 → 48 孔 32.9 s（红）；恢复 → 0.52 s。master trace 29/29 回退、tip 无回退。
- 副作用防护：为了让 exact 路径重新可用后不误伤"孔穿过无关曲面材料"的零件（转向节 -3.0%），
  同一文件 `is_cylinder_inside_box_faces`（`:1221-1256`）被**收窄**为"tool 单一轴向圆柱 + base 所有面为平面或同轴内腔圆柱
  （same_sense=false）"才走 direct trim；否则整体回退历史 BSP/逐次路径。
  `spec_parameterization_eval` 的 CATIA/记录基线在此实现下**逐字复原**（我复跑全量套件含该测试，绿；
  `REPORT.md:110-111` 的说法属实）。收窄本身是保守方向（fallback 得到与 master 相同几何），
  不构成"隐藏行为变化"。

### 4.2 "N 元 vs 逐次 rel 0" 是真的（同模型两条不同路径）

- 批量路径：`evaluate()`（泛型 `K: GeometryKernelTrait + 'static`）→ `BatchKernel::resolve` downcast 具体内核
  → `HybridGeometryKernel::boolean_subtract_many`（`tessellator.rs:358`）折叠进 exact B-Rep + **一次**三角化；
  产品默认的 `AutoKernel::boolean_subtract_many`（`auto_kernel.rs:649`）只在 base+全部 tool 都 Analytic 时启用。
- 逐次路径：`evaluate_with_overrides(&dyn)` / `evaluate_assembly_inputs(&dyn)` 显式传 `BatchKernel::Unavailable`，
  每个 tool 一次 `boolean_op`（`evaluator.rs` 的 `BatchKernel::subtract_many` Unavailable 分支）。
- 测试 `wp_k11_nary_boolean.rs:229-274` 用**同一 AST/同一模型**分别跑两条路径：体积 813150.444078 == 813150.444078
  （打印 rel 0.0）、面数 54 == 54、与闭式解 rel ≤1e-6、最终 solid watertight。**不是两条路径同一实现**。
- 说明：N 元不是真正的"单次 BOP"，而是"N-1 次 exact 修剪折进同一个 B-Rep、中间不三角化/不路由 OCCT、
  最后三角化一次"；REPORT §1 的措辞基本准确（"逐条折进"），未夸大为单次布尔。

### 4.3 响应预算/披露（不是删数据）

见 §2.4。补充：`server.rs:110-149` 只在 `include_mesh` 缺省且"估算网格 JSON + 1 MB 余量 > 5 MB"时省略；
显式 true/false 都尊重调用方；省略时必带 `mesh_included=false` + reason + hint；对 §5 P9 的元数据超限
有 `response_budget_exceeded` 兜底（但只在已 auto_omitted 时设置）。

### 4.4 为快改几何？——否

见 §2.3：29/29 快照 `ANALYTIC_EXACT` 无 degraded；体积/面数/网格顶点数与 master 一致到 1e-15；
STEP 仍是 exact B-Rep；48 孔默认仍带完整网格且网格顶点数与 master 相同。没有更多 FACETED 降级。

### 4.5 越界/红线检查

- `git diff --name-only master...HEAD`：7 个代码文件（kernel ×4、lang/evaluator、app/server、新测试）
  + `docs/evidence/waves/WP-K11/**` + `docs/evidence/gate_s/case_change_records/WP-K11.json`。
- **契约 0 改动**（`aether-contracts`、`T15.0b_contract.md` 均无）；**`tools/gate_s/**` 0 改动**。
- 无删除测试、无 `#[ignore]` 新增、无删 assert（`git diff ... | grep '^-.*assert'` = 0）；既有测试文件一个没改。
- 唯一 scope 边缘：`docs/evidence/gate_s/case_change_records/WP-K11.json` 新文件（按 NEXT_ROUND_PLAN §5.2 的
  `case_change_record` 机制应写；REPORT 也标明是待 Lead 批准的 draft）。**不算越界**，但 Gate-S 用例本身仍未合并。

---

## 5. 问题清单（按严重度，文件:行号）

### P0（**阻塞**，门禁；对应条件 C0）——新验收测试未做 occt feature gate，analytic 测试套件编译失败

- `crates/aether-app/tests/wp_k11_nary_boolean.rs:23` 无条件 `use aether_kernel::auto_kernel::AutoKernel;`，
  而 `AutoKernel` 所在模块被 `crates/aether-kernel/src/lib.rs:1-2` 的 `#[cfg(feature = "occt")]` 门控；
  该测试文件**没有** `#![cfg(feature = "occt")]`（同目录既有 occt 专用测试都有：`export_roundtrip_gate.rs:1`、
  `occt_capability_eval.rs:1`、`occt_mcp_smoke.rs:1`）。
- 复现：`cargo test -j 1 -p aether-app --no-default-features --test wp_k11_nary_boolean -- --nocapture --test-threads=1`
  → **RC=101**，`error[E0432]: unresolved import aether_kernel::auto_kernel`（日志 `target/tmp/rev-k11-nodefault.log`）。
- 影响：Lead 既定 analytic 门禁 `cargo test -p aether-app -p aether-kernel -p aether-lang -p aether-mcp
  --no-default-features`（`docs/evidence/waves/LEAD_DECISIONS.md:159`；`docs/evidence/docs_gate/test_counts.json`
  也维护 `analytic` 测试数 564）在合并后会因这个文件**整包编译失败**。Gate-S 的 analytic 列是 `cargo build`
  不含测试，故 Gate-S 本身不受影响，但测试计数/门禁会红。
- 修法（1 行）：文件头加 `#![cfg(feature = "occt")]`；或把 3 条核心判据改写为 `HybridGeometryKernel`
  （analytic 构建同样可用，且该内核也有 `boolean_subtract_many`），使两构建都覆盖。

### P1（中，结项口径；对应条件 C1）——判据模型族替换未披露 disc/circular 家族仍超预算

- 原 Gate-S 审计用例 `C-AUDIT-M20-performance` 的模型是 **`cylinder(...) |> pattern_circular(count=48)`**
  （`tools/gate_s/cases/c_honesty.json:2050-2068`，模型 `docs/evidence/deep_test/models/s16_pattern48_circ.aether`）。
  WP-S6/S07 后 48 孔 circular 被显式拒绝（我已验证：HTTP 422，0.003 s，错误文本
  `pattern_circular: argument 'count' must be an integer count in 1..=32, got 48`）——替换理由成立。
- 但替换后用的是 **box + linear_pattern 12×4**（`docs/evidence/waves/WP-K11/models/wp_k11_pattern48_linear.aether`），
  是**另一个几何族**。我实测同一 disc 族在 S07 上限 32 孔：**tip 6.67 s（master 21.52 s），仍 >2 s**；
  48 孔需两次 pattern 调用，仍会 >2 s。原因：direct-trim fast path 要求 base 曲面全是 `same_sense=false` 的内腔壁
  （`crates/aether-kernel/src/exact_boolean.rs:1248`），disc 的外圆柱面 `same_sense=true` 被挡 → 走
  BSP+coalesce（trace：32 个 tool，0 次直接修剪，32 次 `analytic_coalesce`）。
- 影响：`REPORT.md:139-141` 只写"多轴/相交孔模式会退化到旧速度"，未量化 disc/外圆柱；`cases/wp_k11_perf.json:28-30`
  只解释 S07，未说替换后的模型换了 body 族。若 Lead 按"M20 = 原审计 disc 家族"验收，则本 WP 未达标。
- **建议**：Lead 明确 M20 范围（平面帽体 vs 所有同轴多孔体）；若前者，register 写明限定；若后者，另开 WP 扩 fast-path
  （允许"与 tool 轴平行的外圆柱面"且工具不与其相交）并把 disc 家族列入 Gate-S。

### P2（低，未披露行为变化；C2）——pattern 步 `ghost_tool_mesh` 静默变 None

`crates/aether-kernel/src/tessellator.rs:400`：N 元批量路径分配结果时 `ghost: None`；
master 的逐次 `boolean_op` 会把最后一个 tool 的 ghost body 存进 handle，pattern 步快照的
`ghost_tool_mesh` 因此由 `Some` 变 `None`（binary packet `has_ghost_mesh=0`）。
`REPORT.md:115-126` 的"已知行为变化"未列这一条；现有测试不覆盖 pattern 步 ghost（`golden_cad_benchmarks.rs:51`
断言的是 drill 步），所以全绿掩盖了它。影响面：前端"刀具幽灵"显示、BOM/检查可能少一个辅助体。
建议：REPORT §4 补记，或批量路径保留最后一个 tool 的 ghost。

### P3（低，Gate-S 覆盖/文档；C3）

- `docs/evidence/waves/WP-K11/cases/wp_k11_perf.json:8` 把替换用例写成 `"build": "default"`，而原用例是
  `"build": "analytic"`（`tools/gate_s/cases/c_honesty.json:2055`）。Gate-S 支持 `"both"`（`tools/gate_s/model.py:83`），
  建议用 `both` 或保留 analytic，否则 analytic-only 构建列丢失该性能覆盖（本 WP 验收测试也只跑 default）。
- 同文件 `:2` 引用的 `docs/evidence/gate_s/case_change_records/0010-wp-k11-m20-performance-cases.json` **不存在**，
  实际记录文件是 `docs/evidence/gate_s/case_change_records/WP-K11.json`（与其它 WP 命名一致）。
- 记录里 `C-AUDIT-M20-response-size` 标 `blocked_on_instrument`（Gate-S v3 无 `response_bytes_lt`）——
  我核对 `tools/gate_s/model.py:38-74` 的断言类型列表，确实没有响应体积断言，**该声明属实**。

### P4（低，文档归因；C4）

- `docs/evidence/waves/WP-K11/REPORT.md:24-27` 把"29 步链 13.9 s → 1.35 s"直接写在真因 A 修复下；
  我只回退 A（保留其它 WP-K11 优化）实测 HTTP 29 步 **7.83 s**（仍红，但已不是 13.9 s）——
  A 是必要条件（回退后判据红），但不是全部 ~10× 的来源；ear-clip O(n³) 修复（`:28-31`）与单次三角化也贡献很大。
  另 `proven_red.json:138` 说 `validate_closed_manifold` 拒绝每一个 exact 钻孔结果；实测 master 的直接拒绝点是
  `boolean_op` 的三角化水密检查（随后进入 BSP+coalesce，29/29 回退属实；`validate_closed_manifold` 是
  `try_direct_analytic_exact_boolean`/新批量折叠的 gate）。数字都能复现，**属表述过强，不是造假**。
- `docs/evidence/waves/WP-K11/REPORT.md:178` 写 final tip `6c7cda2`，实际 tip 是 `60d4337`（其后的 docs-only commit）。

### P5（低，测试夹具注释；C4）

`crates/aether-app/tests/wp_k11_nary_boolean.rs:27-42` 注释称 `chain_29_source()` 是
`docs/evidence/deep_test/models/s16_box29.aether`，实际生成的是 7×4 网格（x 间距 20 mm、y 间距 15 mm），
而冻结的 `s16_box29.aether` 是另一种 28 孔布局（x 间距 15 mm）。体积 oracle 与布局无关所以数值正确；
我也单独用**真实** `s16_box29.aether` 在 tip 上验证（1.371 s / 495,205 B / 体积一致）。
建议把注释改成"与 s16_box29 等价的 29 步夹具"，或直接读冻结模型文件。

### P6（低，测试健壮性）

`crates/aether-app/tests/wp_k11_nary_boolean.rs:212-216` 硬断言 `mesh_included == false`。
它保护了"省略必须披露"，但把"这个模型当前一定超预算"写死；将来网格变小/阈值调整会让它误红。
建议改为"若省略则必须披露"，或同时断言"include_mesh:true 时字节 >5 MB 且 mesh_included==true"。

### P7（低，文档/门禁；C5）

- `crates/aether-kernel/src/exact_boolean.rs:1196-1234` 头注释说"widened what this predicate admits in two directions"，
  实际实现是**收窄**（要求 base 全平面/同轴内腔、tool 单轴、拒绝 same_sense=true 外圆柱）；注释与代码相反。
- `REPORT.md:63` 的 clippy exit 0 我未复跑（只复跑 fmt）；`REPORT.md:61` "49 个 test binary" 我核对为 49，属实。

### P8（info，已披露的 not_covered）

OCCT 侧 BOPAlgo 批量未实现（`REPORT.md:132-136` 已披露，写域外）。默认产品的判据模型全部 Analytic-owned，
判据仍成立；但"OCCT-owned base 的 pattern 批量"没有覆盖（`auto_kernel.rs:649` 的 `all_analytic` 门）。
若 Lead 认为该动作是 WP-K11 必做，则需另开写域小任务；作者已在 §5 标为 not_covered，不算隐瞒。

### P9（info，理论边界）

`server.rs:110-149` 的 5 MB 预算只按**网格**估算；若某响应"纯元数据"就 >5 MB 且未触发 auto_omitted，
不会置 `response_budget_exceeded`。当前判据模型（496 KB）不触发；属理论边界而非现实缺陷。

---

## 6. 未验证处（明确列出，不猜）

1. **作者原始日志出处**：`target/tmp/wp-k11-*.log`、`proven_red.json` 的 raw_log 都在作者机器/本机 target 下，
   我只能核对内部一致性；**无法证明**其 before 二进制确实构建自 `bca6b0b`/`b2cd361`。但我用主树 master `60db96a`
   （不含本分支）的预编译二进制独立得到 82.92 s / 14.04 s / 22.06 MB，与声称值 ≤3% 差异，已足以支撑"量级可信"。
2. **clippy**：未复跑（作者声明 exit 0）；fmt 已复跑通过。
3. **analytic-only 构建（`--no-default-features`）**：我跑了 `cargo test -p aether-app --no-default-features
   --test wp_k11_nary_boolean`，**编译失败 E0432**（见 P0 / C0），这不是"未验证"而是已验证的缺陷；analytic 构建的
   `cargo build -p aether-app --no-default-features`（Gate-S analytic 列用的二进制）不受该文件影响，但我没有
   重新构建它来复跑 Gate-S。修复 C0 后需重跑 analytic 套件确认。
4. **OCCT-owned 模型的 N 元/性能**：批量路径要求全 Analytic（`auto_kernel.rs:649-690`），未实现也未验证。
5. **"转向节 -3.0%"等历史几何回归**：仅通过 `spec_parameterization_eval` 全套件绿间接佐证，未逐模型复测体积。
6. **Gate-S `--fast/--full`**：未跑（`tools/gate_s/**` 不在本 WP 改动内，`response_bytes_lt` instrument 也未合并）；
   Gate-S 用例仍是 draft，需 Lead 在 Gate-S 侧落地。
7. **性能的 release 构建 / 冷启动**：所有数字是 debug 构建；没有验证 release 下的绝对时间（只会更快，判据不因此失效）。
8. **多轴/相交孔、孔与外圆柱相交等边界几何**：未系统测试；按代码这些会回退 BSP（正确但慢），是已知设计取舍。

---

## 7. 附：关键复跑命令与环境

```bash
cd /g/newcad/.worktrees/WP-K11
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K11
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1

# 1) 三条判据 + 精度（截尾日志：target/tmp/rev-k11-final-accept.log）
cargo test -j 1 -p aether-app --test wp_k11_nary_boolean -- --nocapture --test-threads=1

# 2) 全量（截尾日志：target/tmp/rev-k11-suite.log）→ 251 passed / 0 failed / 0 ignored，49 binaries
cargo test -j 1 -p aether-kernel -p aether-app

# 3) fmt
cargo fmt --all -- --check

# 4) HTTP before/after（本机主树 master 二进制 target/debug/aether-app.exe vs worktree 二进制）
#    aether-app --serve <port>；POST /api/evaluate；GET /api/snapshot/<i>/binary

# 5) 破坏性验证（均已 git checkout 恢复；详见 §3 日志 rev-k11-destruct*.log）
#    ① 阈值 0.1；② auto_omitted=false；③ exact_boolean.rs:1766,1782 方向回退

# 6) analytic 门禁（C0 复现；日志 rev-k11-nodefault.log）→ 当前 FAIL（E0432），修 C0 后应重跑
cargo test -j 1 -p aether-app --no-default-features --test wp_k11_nary_boolean -- --nocapture --test-threads=1
```

**审查期间对工作树的改动**：仅本文件 `docs/evidence/waves/WP-K11/REVIEW.md`；破坏性验证的临时改动全部
`git checkout --` 恢复，最终 `git status --short` 为空，tip 仍为 `60d4337`。

---

# 追加复审（2026-12-07）：WP-S8 B1/B2「产品交付通道回归」修复

> 触发：WP-S8 独立审查的 B1（产品两通道不一致，owner=WP-K11）与 B2（loft 交付网格非水密）。
> 修复链：`ba8fd22`（B1 缓存守卫）+ `d51987f`（B2 披露 + 产品通道回归测试）+ `dc0b748`（证据）；
> merge `d17dfff` 入 master。本次在 **`G:/newcad/.worktrees/lead-master`** 上独立复审：测试时 HEAD
> `1550024`；提交本节时 lead-master 已并进 `09b0789`，但 `git diff 1550024..09b0789 -- crates/aether-kernel/src
> crates/aether-app/src crates/aether-app/tests crates/aether-contracts` 为空（期间只有 WP-K8 的 OCCT NURBS 桥
> 与文档变化，与本 WP 路径无关），故下表数字对当前 HEAD 仍然有效。
> 纪律：本次复审**只改本文件**（追加本节），未改任何代码/测试，未执行任何 checkout/reset/stash/rebase。
> 环境：`CARGO_TARGET_DIR=G:/newcad/target/WP-K11`（用 lead-master 源码重建；产品二进制
> `sha256 2ca197f0564823c80e0254614a53370beabedcb9e523ee7137da1fb2491059a3`）、`RUST_TEST_THREADS=1`、
> `cargo -j 1`、同机 Windows/MSYS2 debug。本次原始日志：`G:/newcad/target/tmp/rev-k11-b1/*.log`（本机）。

## 8.1 判定

**修复可信，本 follow-up 无阻塞项。** 三条问题分别回答：

1. **两通道一致性（B1）：已真正修复，独立复现。** 缓存复用前现在必须证明"句柄 stored mesh 就是 facet report
   描述的那张交付网格"（三角数相等 + 散度积分体积 1e-9 相对，`tessellator.rs:419-446`、`:675-695` 守卫）。
   我用 lead-master 重建的产品二进制独立跑：`wp_k11_delivery_consistency` **2/2 PASS**、
   `wp_s8_delivery_consistency` **4/4 PASS**、产品 HTTP 现测 4 种形状 snapshot 与 STL **三角数全等、体积 rel
   ≤ 2.364e-9**（loft 604/604；修复前为 20 tri/128,640，+10.38%）。缓存回归确由 WP-K11 的 `acb8790` 引入
   （`git show ba8fd22^` 中确为无校验复用），不是 WP-S8 的历史问题。
2. **性能收益无回退：** 48 孔 **0.516 s**、29 步链 **1.425 s**、默认 `/api/evaluate` 响应 **505,051 B
   / 505,134 B（HTTP 复测）**，三条判据仍全绿；N 元 vs 逐次体积 rel **0.0**、ghost parity 1404==1404。
   守卫本身的 O(triangles) 成本在计时中不可见（与修复前 0.510/1.354 同量级，差异为机器抖动 + 后续 master
   merge 带来的字段增量）。
3. **新披露（open delivery mesh 的 degraded 语义）：实质诚实，但字段级仍有歧义（残余风险，不阻塞）。**
   loft 交付网格确为 304 welded boundary edge，`representation_honesty.degraded=true` 且 reason 明确写
   "the exact B-Rep is closed, but the delivered tessellation is not: 304 boundary edge(s)…"，不再是静默裂缝；
   `is_watertight` 保持 solid 级（exact B-Rep 闭合）语义，与契约 D6"单壳 sew 代理、不是水密完整定义"一致。
   **但**（a）`ConstructiveStepSnapshot.is_watertight` 字段本身没有文档注释说明它是 solid 级，
   只读该字段的调用方仍会看到 `true`；（b）`/api/export/stl` 文件本身不带降级标记；
   （c）闸门的 watertight 断言仍看 `is_watertight`，不会暴露交付网格不闭合。建议按 §8.4 R1 收口。

结论用一句话：**B1 真修且独立验证；B2 是"带证据的 not_covered + 显式披露"，不是把非水密说成水密；
本 follow-up 可合并/结项，剩余两项为文档/字段级建议。**

## 8.2 round-1（本人上一轮）条件的处置核对

| round-1 条件 | 处置 commit | 核对结果 |
|---|---|---|
| C0 阻塞：验收测试缺 `#![cfg(feature = "occt")]`，analytic 门禁编不过 | `fca89ad` | **已关闭**：`wp_k11_nary_boolean.rs:1` 已有文件级 gate；本条同 commit 还改 ghost parity/冻结模型 |
| C1：M20 判据模型族替换需重定范围/披露 disc 残余 | `fca89ad` | **已按"partial + 诚实暴露"关闭**：REPORT 记 `fixed 3 / resolved 0 / not_covered 3`；新增 disc32 FAIL 用例（`cases/wp_k11_perf.json`），REPORT §5 明写 disc32=6.62 s 未达标 |
| C2：pattern 步 `ghost_tool_mesh` 静默丢失 | `fca89ad` | **已修复**：`tessellator.rs` 批量路径携带 last fold 的 ghost；独立 perf 输出 `ghost parity: batched=Some(1404) sequential=Some(1404)` |
| C3：Gate-S 草案 build 列/记录文件名 | `fca89ad` | **已修**：用例 build=`both`，记录引用改为 `case_change_records/WP-K11.json`，新增 disc32 用例 |
| P5：29 步夹具与冻结 `s16_box29` 不是同一模型 | `fca89ad` | **已修复**：现按冻结模型 8+8+8+4、x/y 15 mm 生成（`wp_k11_nary_boolean.rs:37-53`） |

## 8.3 独立复跑（lead-master HEAD `1550024`，本机）

| # | 命令 / 对象 | 我的实测 | 作者证据 | 结论 |
|---|---|---|---|---|
| 1 | `cargo test -j 1 -p aether-app --test wp_k11_delivery_consistency -- --nocapture` | **2 passed / 0 failed**（0.17 s）；loft 604/604 rel 2.36e-9，cylinder 216/216 rel 2.28e-9，box 12/12 rel 0，box-hole 176/176 rel 8.79e-10；loft `degraded=true`+304 boundary，其余 `degraded=false`+0 boundary | 2 passed (`raw/delivery_e2e_test.log`) | **PASS** |
| 2 | `cargo test -j 1 -p aether-kernel --test wp_s8_delivery_consistency -- --nocapture` | **4 passed / 0 failed**（0.53 s）；A06 reported=116544.000000 / stl=116544.023930 / step=116544.000000、facets=22780、A06 rel=2.056e-7；A07/A08 数字与作者一致 | 4 passed (`raw/wp_s8_delivery_consistency_after_fix.log`) | **PASS** |
| 3 | `cargo test -j 1 -p aether-app --test wp_k11_nary_boolean -- --nocapture --test-threads=1` | **4 passed**；48 孔 **0.516 s**、29 步 **1.425 s**、响应 **505,051 B**（`mesh_included=false`）、N 元 vs 逐次 rel 0.0（54 面）、ghost 1404==1404 | 0.510 s / 1.354 s / 495,221 B | **PASS（无回退）** |
| 4 | `cargo test -j 1 -p aether-kernel -p aether-app`（额外回归） | **359 passed / 0 failed / 0 ignored，59 个 test binary，RC=0** | 334 passed/57 binaries（作者基线 master 较早，多了后续 WP-I2 测试） | **PASS** |
| 5 | 独立产品 HTTP 探针（本机 lead-master 二进制，非作者日志） | 见下表；29 步默认响应 **505,134 B** | `raw/delivery_probe_after_fix.log` | **一致** |

独立产品 HTTP 探针（`POST /api/evaluate` 的最终 snapshot mesh vs `POST /api/export/stl` ASCII STL，按文件文本积分）：

| 形状 | snapshot tri / vol (mm³) | STL tri / vol (mm³) | 相对误差 | boundary edges | is_watertight | degraded |
|---|---|---|---|---|---|---|
| `loft_s07b` | 604 / 116,662.426471 | 604 / 116,662.426747 | **2.364e-9** | **304** | true | **true**（reason 含 "304 boundary edge(s)"） |
| box 100×80×50 | 12 / 400,000.000000 | 12 / 400,000.000000 | 0 | 0 | true | false |
| cylinder ⌀60×60 | 216 / 169,277.246127 | 216 / 169,277.246513 | 2.277e-9 | 0 | true | false |
| box − ⌀20 通孔 | 176 / 384,356.551099 | 176 / 384,356.550761 | 8.788e-10 | 0 | true | false |

> 修复前对照（作者 `raw/delivery_probe_before_fix.log`，与 WP-S8 复审者的独立探针数值一致）：
> loft 604→**20 tri / 128,640（+10.38%）**、cylinder 216→**156 tri（+0.19%）**、box/box-hole 正常。
> 我未重新构造 pre-fix 状态（本轮纪律只允许改 REVIEW 文件），但已核对 `git show ba8fd22^` 的
> `delivery_tessellation` 确为"report 存在 + 容差相同即无校验复用"，与 before 现象/根因一致。

## 8.4 问题清单（本次追加，均非阻塞）

**R1（低，残余风险）——`is_watertight` 字段级歧义 + STL 通道无降级标记。**
`crates/aether-contracts/src/lib.rs:236` 的 `ConstructiveStepSnapshot.is_watertight` 没有字段文档；
契约 D6 只把 solid 级 `is_watertight` 定义为"单壳 sew 代理，不是水密完整定义"。本次让 loft 的
`is_watertight=true` + `degraded=true` 并存，语义上正确（B-Rep 闭合），但只读 `is_watertight` 的调用方会以为
交付网格闭合；`/api/export/stl` 的文件头/响应也没有降级标记。建议（择一或组合）：
① 给 `ConstructiveStepSnapshot.is_watertight` 补字段文档，明确"solid 级、交付网格闭合看
`representation_honesty`"；② Gate-S 增加 `delivery_mesh_watertight` 一类断言（`FIX_delivery_regression.md`
§7.2 已提出，属 gate 写域）；③ STL 导出响应加 `X-Delivery-Mesh-Degraded`/JSON 包装。**不是把非水密说成水密**
（degraded 原因已写明 304 boundary edge），但当前信息只在 honesty 记录里。

**R2（低，证据归因）——B2 水密化尝试的失败归因不严谨。**
`raw/b2_attempt_watertight_mesh.log` 显示该尝试把 loft 交付网格从 604 tri/116,662 改为
**1196 tri/118,360.438（+1.46%）**，即不仅闭合方式变了，交付网格的几何本身也变了；因此
`FIX_delivery_regression.md:74` 与 `REPORT.md` 把底盘基线失败说成"水密后的网格让干涉窄相检测出 6 条**真实**
车体干涉"证据不足——也可能来自网格形状变化。该尝试已回退、未合入，**不影响本次结论**，建议把措辞改为
"水密化尝试同时改变了交付网格体积（+1.46%）并触发冻结底盘基线，无法在不动底盘包的前提下验证"。

**R3（低，防再犯强度）——B1 的缓存身份校验是"三角数+散度体积"，不是网格身份。**
理论上两张三角数相同、体积相同的不同网格仍可穿过校验（现实中的回归是 604 vs 20，被强约束挡住）。
若要更强，可在 `FacetToleranceReport` 上带 mesh 指纹（例如固定顺序顶点坐标的 hash）或存"交付网格
provenance tag"，成本很低；当前实现足以防已发生的回归，不阻塞。

**R4（info）——boundary 审计只统计"1-owner"边。**
`tessellator.rs:374-411` 只把出现 1 次的 welded 边计为 boundary；闭合但非流形（3+ 面共边）的交付网格
`boundary=0` 且不会被披露。B2 的现场是开放裂缝（1-owner），该口径足够；若以后要覆盖"闭合但非流形"，
需另加 manifold 检查（polyscope 口径）。

**R5（info，文档小错）——新测试的注释与断言不一致。**
`wp_k11_delivery_consistency.rs:10-11` 说断言"不是固定三角数（build-agnostic）"，但
`:189-202` 实际断言冻结参考三角数 604/216/12/176。断言本身是好事（防再次静默换网格），
只是注释应改为"两通道一致 + 冻结三角数参考；analytic 构建也通过（作者 `raw/delivery_e2e_test_analytic_build.log`）"。

## 8.5 未验证处（本轮）

1. **`--no-default-features` analytic 构建变体**：未独立复跑（作者证据
   `raw/delivery_e2e_test_analytic_build.log`：2 passed；新测试不 import occt-gated 类型，
   两构建都可编译运行，我核对了源码结构与 `auto_kernel` 无引用）。默认构建（产品默认）已独立复跑。
2. **pre-fix 状态的独立重放**：未做（本轮不允许改代码/测试）。before 数字取自作者日志 + WP-S8 复审者的
   独立探针，且已用 `git show ba8fd22^` 核对 pre-fix 代码确为无校验复用。
3. **Gate-S `--fast/--full`**：未跑（本修复不改 `tools/gate_s/**`；A-S7b 等冻结用例断言的是 solid 级
   `is_watertight`，本次保持 true 故不会翻转；交付网格闭合断言仍缺 instrument——见 R1②）。
4. **B2 水密化本身**：仍未修（304 boundary edges），本轮只验证"披露诚实 + 两通道同一 open mesh"。
5. **后续 master merge 的影响**：本次以 lead-master HEAD `1550024` 为准（含 WP-I2 等后续 merge）；
   性能响应字节比我 round-1 在 WP-K11 分支测的略大（505 KB vs 495 KB），属 master 新字段增量，
   仍远低于 5 MB，不构成 K11 回退。

## 8.6 本次追加复审的复跑命令

```bash
cd /g/newcad/.worktrees/lead-master
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/WP-K11
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1

cargo test -j 1 -p aether-app --test wp_k11_delivery_consistency -- --nocapture --test-threads=1
cargo test -j 1 -p aether-kernel --test wp_s8_delivery_consistency -- --nocapture --test-threads=1
cargo test -j 1 -p aether-app --test wp_k11_nary_boolean -- --nocapture --test-threads=1
cargo test -j 1 -p aether-kernel -p aether-app        # 额外回归：359 passed / 0 failed
# 独立 HTTP 探针：aether-app --serve 7960，POST /api/evaluate + /api/export/stl
```

