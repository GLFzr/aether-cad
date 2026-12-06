# WP-S4 独立审查报告（无项目历史记忆）

> 审查对象：`task/WP-S4`（worktree `G:/newcad/.worktrees/WP-S4`，HEAD **077d870**，基线 master **e306129**）
> 审查方式：读代码/证据 + 复跑判据 + 破坏性验证 + 独立合法件探测（临时探针测试已删除，产品代码/测试零残留）。
> 结论只针对本次 diff（`git diff master...HEAD`，22 文件 +3335/−31）。

## ① 判定

**不可信（当前树不可合并；2 个阻塞项 + 2 个中等项）**

- 核心工作是真的：不变量层确实落在**求值器**（`crates/aether-lang/src/evaluator.rs`，非 OCCT-only），两条行为判据在基线上真红、修复后真绿，F07 体积守卫可破坏验证有效，全部门禁数字复跑一致。
- 但新加的"请求可容纳性（上界）"启发式**误杀合法特征**（见 B1/B2），且 `REPORT.md` 明确声称"不引入误杀"（`docs/evidence/waves/WP-S4/REPORT.md:29-31`）——该声明被实测推翻。这是产品级回归（master 上这些请求成功，本分支拒绝），不是"保守一点的拒绝"：错误信息断言"执行会产出自交体"，而两个后端实测都能正确构建。

### 阻塞项（合并前必须修）

**B1. 上界检查用"面的最小 bbox 边长"判接触方向，方向无关 → 误杀平面竖边圆角/倒角**
- 代码：`evaluator.rs:973`（`face_min_span_mm` = 面 bbox 最小非零边长）+ `evaluator.rs:1072-1107`（每个面按选中边数 `count>=2 → 2x <= span`，否则 `x <= span`），`evaluator.rs:1088` 触发。
- 实测（本次独立探针，默认构建）：
  - `box(400x300x20) |> fillet(edges(convex && parallel(+Z)), radius=12mm)` → **Err**："face … is only 20.000 mm across and carries 2 selected edge(s) … needs 24.000 mm"。但同一请求在 **解析内核直接调用** 成功：`delta=-3374.1298807305284`、blend radii `[12,12,12,12]`；**OCCT 内核直接调用**也成功：`delta=-2472.213157661259`。接触方向是水平（长 300/400 的面），代码却拿厚度 20 去卡 2r。master 上该请求成功（旧求值器无此检查）→ **回归**。
  - `box(100x80x50) |> fillet(竖边, radius=30mm)` → **Err**（needs 60 > 50）；`box(400x300x20) |> chamfer(竖边, d=12mm)` → **Err**。同类。
- F07 相关延伸：该检查**不区分凸/凹**，对凹选择也用凸角模型。OCCT 构建下 `L 形件(100x10x10 ∪ 10x80x10) |> fillet(edges(concave && parallel(+Z)), radius=6mm)` 求值器 **Err**（"face … only 10.000 mm across and carries 3 selected edge(s) … needs 12.000"），而 **OCCT 内核直接调用成功**（gain `+77.25666117692163`）→ 合法凹圆角被**另一个不变量**误杀，和 `invariant_does_not_kill_concave_fillet` 只覆盖良性 fixture（面 50mm 宽、r=2）形成盲区。
- 根因：接触距离应为 `r·cot(θ/2)`（θ=材料内角；90° 时=r），且必须沿**垂直于该边的面内方向**度量；不应取全轴最小 bbox 边长，也不应对凹特征套用。

**B2. 链式圆角（同默认 tag、不同半径）被误判为"静默缩径"**
- 代码：`evaluator.rs:1273` `let tag = get_text(args, "tag", call.op_name.as_str())`（默认 tag 就是 op 名 "fillet"）+ `evaluator.rs:1129-1134`（按 `provenance_feature == feature_tag` 收集**结果中所有** blend 面半径）。
- 实测：`box(100x80x50) |> fillet(top edges, 6mm) |> fillet(bottom edges, 2mm)` → **Err**："the result's blend radius is 6.000000000 mm, but the requested radius is 2.000000000 mm"；两次调用内核都成功（旧求值器返回 Ok）。这是最常见的多半径圆角用法，默认构建产品回归；现有测试全部用单次圆角，无法发现。
- 修复方向：每步唯一 feature tag（或只比较本步新增面），并补链式不同半径回归测试。

### 中等项

**M1. "算不出就不检"的静默放行确实存在，且产品路径看不到记录**
- `evaluator.rs:1032-1036`（selector 证据不可用→`return Ok(report)`）、`1051-1060`（边元数据不全→Ok）、`1155-1161`（无 blend 圆柱，如 OCCT 环面过渡→跳过半径）、`1238-1246`（闭式期望值不可校准→只查方向）都返回 **Ok**。
- 这些原因只写进 `FeatureInvariantReport.coverage_notes / volume_check_disabled_reason`，而产品调用点 `evaluator.rs:1552/1562` 用 `verify_bevel_result(...)?;` **丢弃 report**，快照/HTTP/MCP 无任何降级字段。故 `REPORT.md:29` 的"不静默跳过（可审计覆盖）"只在库层成立，产品层是静默接受。不阻塞三条判据，但 WP-S9 的 `audit_geometry_health` 若复用不变量将需要这个通道。

**M2. 证据引用错误（不影响代码，但 REPORT 举证链有假）**
- `REPORT.md:77` 用 `raw/baseline_s02_chamfer_plus46.txt` 证明 s02_bracket 基线 `+46.282602`；该文件实际内容是 **WP-I10 design-table/scan 探针日志**，不含该测量。数字本身真实（`docs/evidence/gate_s/report_baseline_v2.json` 的 `C-AUDIT-A03-chamfer-upper-bound` observed=545193.632902112），但引用张冠李戴。

**M3. 既有期望值更新：真实必要、方向正确，但有两处小过度声明**
- 已实测：master 版两测试在**新**产品下红（gold 在旧 audit 断言失败；mcp 在 `snapshots[1]` 失败），在**旧**产品（master evaluator）下绿 → 更新是被语义变更强制的，不是为变绿而放宽。
- 新断言对"诚实"维度更强（显式拒绝 + 可诊断错误）；自愈循环"打 1 个 patch"的覆盖在 mcp 测试用**合成** warning 保留，gold 测试内改为"干净工作区 0 patch"（本地机制断言变弱，包级覆盖仍在，且 kernel 层有真实自愈测试）。
- `docs/evidence/gate_s/case_change_records/WP-S4.json:21` 声称"patched_source 里半径变成 2.0"被测试验证，但新测试并未断言 `patched_source` 内容（只断言 `patches_applied==1` 且无 warning）；`ledger.jsonl:19` 的 "assertions are equal-or-stronger" 对 golden 局部断言偏乐观。建议改口径或补断言。

## ② 判据复跑表

环境：`cd /g/newcad/.worktrees/WP-S4`；`PATH` 加 cargo；`TMP=G:\newcad\target\tmp`；`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S4`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；全部 `-j 1`，输出重定向。

| # | 判据/门禁 | 命令 | 实测 | 结论 |
|---|---|---|---|---|
| 1 | 三条判据（默认） | `cargo test -j 1 -p aether-lang --test wp_s4_invariants` | **3 passed; 0 failed** | ✅ 与 REPORT 一致 |
| 2 | kernel+lang | `cargo test -j 1 -p aether-lang -p aether-kernel` | **28 个 test target 全 ok，0 failed**（exit 0） | ✅ |
| 3 | workspace 默认 | `cargo test -j 1 --workspace --no-fail-fast` | **79 个 test target 全 ok，0 failed**（exit 0） | ✅ 与 REPORT 79/79 一致 |
| 4 | OCCT 门禁 | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt --no-fail-fast` | **54 个 test target 全 ok，0 failed**（exit 0） | ✅ 与 REPORT 54/54 一致 |
| 5 | OCCT 不变量 | `cargo test -j 1 -p aether-lang --features occt --test wp_s4_invariants` | **4 passed; 0 failed**（含 occt 凹圆角端到端） | ✅ |
| 6 | fmt | `cargo fmt --all -- --check` | rc=0（无输出） | ✅ |
| 7 | clippy | `cargo clippy -j 1 --workspace --all-targets -- -D warnings` | rc=0（仅 Checking…Finished） | ✅ |
| 8 | Gate-S fast / lie_count | 未运行（本次审计未调用 `tools/gate_s/run.py`） | — | **未验证**（REPORT 自述为"推理，未修改 Gate-S"） |

补充对照（独立探针，默认构建，产品求值路径；临时测试已删除）：

| 案例 | 结果 |
|---|---|
| `probe_fillet` R6（Gate-S 正例） | Ok，vol 390953.735039（与 Gate-S oracle 一致） |
| `box+hole |> fillet(convex, 3mm)` | Ok（合法件不误杀） |
| `100x80x6 薄板 |> fillet(convex, 2mm)` | Ok（合法薄壁小圆角） |
| `box 100x80x50 |> chamfer(convex, 2mm)` | Ok，vol 398207.99999999994 → 去料 **−1792.000000**（与 gate 草案 oracle 1e-9 内一致） |
| `s02_bracket.aether`（A03 审计件） | Err："… only remove material … gained 46.282602 …"（与 gate 草案期望一致） |
| `R40 plate` / `R20 cube` | Err，错误文本含 fillet/cannot be built（与判据一致） |
| 合法竖边 R12（400x300x20）/ 链式 R6→R2 / OCCT 凹 R6（L10） | **Err（误杀，见 B1/B2）** |

## ③ 破坏性验证记录

每次修改后 `cargo test -j 1 -p aether-lang --test wp_s4_invariants`，随后 `git checkout HEAD -- crates/aether-lang/src/evaluator.rs` 恢复并复跑。

| # | 回滚/篡改的 hunk | 结果 | 结论 |
|---|---|---|---|
| ① | `evaluator.rs:1072` `if !base_faces.is_empty()` → `if false`（关掉请求可容纳性/上界检查） | **R40_fillet_is_error_not_silent_shrink FAILED**：求值返回 Ok，volume `191313.3772625807`（−52.17%），与 proven-red 基线数值逐位一致；另 2 条通过 | 该检查是 R40 判据的承重 hunk（半径注解仍是 40、体积比 0.66 落在 [0.5,3] 内，只能靠上界抓） |
| ② | `evaluator.rs:1063-1065` `all_selected_edges_convex = …all(...)` → `= true`（凹也启用体积不变量） | **invariant_does_not_kill_concave_fillet FAILED**："gained 42.920367 mm^3 … Refusing"；另 2 条通过 | F07 守卫是承重的，删除即误杀合法凹圆角（与 15A 教训一致） |
| ③ | `evaluator.rs:1199` `if delta > volume_noise_tolerance` → `if delta < -volume_noise_tolerance`（符号反向） | **0 passed; 3 failed**：`chamfer_volume_change_sign_is_correct` 在方向错误文本断言处红（实际得到 "measured removal -9.034315 … outside bounds"），R40/F07 也连带红（控制例合法 chamfer 被拒） | 符号判据承重 |
| 恢复 | `git checkout HEAD -- crates/aether-lang/src/evaluator.rs` | **3 passed; 0 failed** | 恢复后绿；最终 `git status --short` 仅 REVIEW.md |

既有期望值更新的必要性验证（额外）：

| 组合 | 命令 | 结果 |
|---|---|---|
| master 测试 + master 产品（还原 evaluator/测试/服务端三文件） | `cargo test -p aether-app --test golden_cad_benchmarks gold_04` / `cargo test -p aether-mcp --lib test_ai_mistake_noop_boolean_and_auto_heal` | 两条各 **1 passed**（旧断言在旧行为下成立） |
| master 测试 + 新产品 | 同上 | gold **FAILED**（旧 `WARN_FILLET_DEGRADED` 断言不再成立，断言位置 `golden_cad_benchmarks.rs:157`）；mcp **FAILED**（`snapshots[1]` 索引，`server.rs:812`）→ 更新是强制的 |
| 验证后恢复 | `git checkout HEAD -- …` | 工作区干净（HEAD 077d870） |

其他核查：
- 出处：基线 `92af7b5` 是 master 祖先；修复提交 `0ce7fa6` 存在；两次合并 `d824594`/`cd6b88f` 存在；HEAD 077d870 仅证据提交。
- 写范围：`evaluator.rs` + 新测试 + 两处既有测试 + waves/WP-S4 + case_change_records + ledger；两处 scope 外测试更新有 master 上已有的 **D-027 追认**（`docs/evidence/waves/LEAD_DECISIONS.md` D-027）→ 不判越界。未动契约、未动 kernel、未动 Gate-S 工具。
- 无删除/`#[ignore]`/`should_panic`/容差放宽；两个被改测试文件的 `#[test]` 数量与 master 相同。
- 自愈记账：REPORT §5.2 与 D-027 如实写明"产品级自愈对圆角不再可达"；kernel 层真实自愈测试存在（`crates/aether-kernel/tests/auto_kernel.rs:150-179`、`wp_s2_representation_honesty.rs:71,148`、`brep_ssi_suite.rs:250`），不属"把不可达说成可用"。mcp 测试的合成 warning 在代码注释里被称作 "a real healing warning"，措辞略误导（reason 字符串与 REPORT 都写明 synthetic）。
- A01：本 WP 未修（REPORT §5.5 明示由 WP-S5 负责）；WP-S5 的 `draft_1p5_measured_1p5`/`draft_2_measured_2` 在本次 `-p aether-kernel` 复跑中绿，未发现该 WP 借用 A01 功劳。

## ④ 问题清单（按严重度，文件:行号）

1. **【阻塞】上界检查方向无关，误杀合法竖边圆角/倒角** — `crates/aether-lang/src/evaluator.rs:973,1072-1107,1088`。证据：400x300x20 板竖边 R12 被拒，解析/OCCT 内核均能构建（−3374.13 / −2472.21）；100x80x50 竖边 R30、400x300x20 竖边倒角 d12 同类被拒。REPORT `docs/evidence/waves/WP-S4/REPORT.md:29-31` 的"不引入误杀"与实测相反。
2. **【阻塞】链式圆角同默认 tag 导致跨特征半径比对** — `evaluator.rs:1129-1134` + `evaluator.rs:1273`。证据：`fillet(top,6) |> fillet(bottom,2)` 报 "blend radius is 6 … requested 2"，两次内核调用均成功。
3. **【阻塞·F07 延伸】上界检查也作用于凹选择，OCCT 合法凹圆角被误杀** — `evaluator.rs:1072-1107`（未用 `all_selected_edges_convex` 门控）。证据：OCCT 下 L 形 10mm 厚件凹 R6 求值 Err（"needs 12.000"），AutoKernel 原语直接调用成功（+77.2567）。`invariant_does_not_kill_concave_fillet` 的 fixture 面宽 50、r=2，覆盖不到该情形。
4. **【中】算不出就 Ok，且 report 被产品层丢弃** — `evaluator.rs:1032-1036,1051-1060,1155-1161,1238-1246` 放行；`evaluator.rs:1552,1562` 丢弃 `FeatureInvariantReport`。产品/快照无 `coverage_notes`、`volume_check_disabled_reason` 通道，"可审计覆盖"只在库层。
5. **【中】证据引用错文件** — `docs/evidence/waves/WP-S4/REPORT.md:77` 指向 `raw/baseline_s02_chamfer_plus46.txt`，该文件实际是 WP-I10 sweep 日志，不含 +46.282602（数字本身见 `docs/evidence/gate_s/report_baseline_v2.json` C-AUDIT-A03）。
6. **【中】case record / ledger 过度声明** — `docs/evidence/gate_s/case_change_records/WP-S4.json:21` 声称断言了 `patched_source` 半径 2.0（测试未断言）；`docs/evidence/baseline_changes/ledger.jsonl:19` "equal-or-stronger" 对 golden 局部的自愈断言偏乐观（该测试内改为 0 patch，机制覆盖移到 mcp 合成 warning）。
7. **【低】被拒特征的结果 handle 不释放** — `evaluator.rs:1552/1562` 在 `apply_fillet` 成功后因不变量 Err，kernel handle 表仍保留该 B-Rep；trait 无 release 语义（`aether-contracts/src/lib.rs:621-700` 附近无释放 API），重复非法请求会累积内存。成功路径同样留存，故仅低危。
8. **【低】错误文本把"上一条合法圆角面"说成"silently shrunk/replaced"** — `evaluator.rs:1171-1183`，与 B2 同源，误导诊断。

## ⑤ 未验证 / 无法验证

- **Gate-S fast 未跑**：`lie_count` 变化、`C-SILENT-fillet_too_big` 是否 LIE→PASS(required_rejection) 只有 REPORT 的推理（其自己也标注"推理，未修改 Gate-S"），本次未调用 `tools/gate_s/run.py`，故 Gate-S 门禁结果**未验证**。
- **master 全量套件未在本机重跑**：只用 master 版 evaluator + master 版两条测试验证了"旧断言在旧行为下成立"，未重跑 master workspace/occt 全量。
- **OCCT 全 workspace 未跑**：只跑了 Lead 门禁的三包子集 + `wp_s4_invariants` + 独立探针；`aether-mcp`/`aether-lang` 的 occt 全量测试不在门禁命令内，未验证。
- **Linux/CI 未验证**（本机 Windows/MSVC + OCCT prebuilt）。浮点容差 1e-9/1e-6 的跨平台表现未测。
- **HTTP/MCP 端点级误杀复现**：B1/B2 通过 evaluator 公共 API（与产品同一 `execute_call_on_kernel` 路径）与内核直接调用证明，未再经 `/api/evaluate` 或 MCP `aether_apply_code_patch` 走一遍完整 HTTP/JSON-RPC。
- **未覆盖"部分成功圆角（D-024 允许的 success+warning）"是否会因体积下界变成 Err**：需要构造多边选择中部分边不可加工的可执行用例，本次未构造验证。
- 独立探针测试 `crates/aether-lang/tests/zz_review_probe.rs` 为审查临时文件，已删除；最终 `git status` 只有本 REVIEW.md（未跟踪），产品代码/测试/证据零改动。
