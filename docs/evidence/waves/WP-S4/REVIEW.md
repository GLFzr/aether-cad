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

---

# 终审（第三轮独立审查；无历史记忆）

> 对象：`task/WP-S4` tip **e627859**（= 修复提交 `8ceaf6c` "demote pre-build contact bound to WARN…" + `git merge 92d26d4`；merge parents 已核实）。
> diff：`git diff 92d26d4...HEAD` = 5 个 crate 文件（`aether-lang/src/evaluator.rs` +814、新测试 +666、app gold 测试、mcp `server.rs` 的 `mod tests`、mcp `wp_s9_honesty.rs`）+ 证据/文档；**未动契约、未动 `crates/aether-kernel*/**`、未动 `tools/gate_s/**`**。
> 方法：读代码/证据 + 复跑判据 + 破坏性验证（4 组，均 `git checkout` 恢复）+ 独立探针（只调公共 API；合法件/不可行件/近半跨件；OCCT 权威件 `OcctKernel` 直调）。临时探针文件已删除，产品代码/测试零残留。

## ① 判定：**不可信（2 个阻塞项 + 3 个中等项 + 2 个低项）**

先确认上一轮 3 个阻塞项**确已修复**，且本轮要求的判据全部复现：

- 上一轮 B1（bbox 最小边长误杀竖边圆角）、B2（链式 fillet 默认 tag 冲突）、B3（凹选择套凸模型）都有**非空断言**的回归测试，且真绿（见 §② 表 5 与 §④ 回归用例清单）；两条既有 `rewriter` 伺服阀夹具单测由红转绿。
- R40 的拒绝**仍是后置实测**（不是靠 warning）：错误文本 `measured material removal is 208686.622737 mm^3, outside the accepted bounds [252715.122783, 947681.710437] around the closed-form 315893.903479`；关掉体积带后 R40 立刻以 `191313.3772625807`（−52.17%）静默成功（③-E4）——体积带是 R40 的**承重 hunk**。
- R20 由**实测半径恒等**拒绝（`newly produced blend radius is 9.600159912` vs 20）；关掉半径恒等后 R20 以 `118.53676833019962`（−88%）静默成功（③-E1）——它只在"内核自愈降级（warning）"路径上承重（此时体积量级被 D-024 关闭）。
- A03 方向检查仍生效（+9.034315 mm³ → Err）；关掉方向检查后产品仍 Err（band 兜底），测试红在方向错误文本断言（③-E2）。

**但"纠错不是放宽"只成立一半，且 0.8 的校准论证被独立实测推翻，当前树不可合并。**

### 阻塞项

**B1. 解析圆角体积带下限 0.8 误杀合法圆角；"最低合法实测 0.887×、两侧 10.9%/21.0% 裕度"的校准结论不成立。**
- 代码：`crates/aether-lang/src/evaluator.rs:1031`（`INVARIANT_ANALYTIC_FILLET_LOWER_FRACTION = 0.8`）、判定 `evaluator.rs:1478`。
- 实测（默认构建、产品同一求值路径；`box(10,10,10) |> fillet(edges(convex), 4.9mm)`）：
  - 本分支：**Err** — `measured material removal is 487.473679 mm^3, outside [494.648649, 1854.932435] around the closed-form 618.310812`（ratio **0.7884**）。
  - master（无不变量的产品）：**Ok**；OCCT 权威件 `OcctKernel::apply_fillet`：**Ok**，removal **460.751237**，结果 14 个圆柱面半径全 = 4.9（合法 rolling-ball）。同一请求在本分支被拒 = **产品回归**。
  - 尺度不变、非玩具件也复现：`box(40,40,40) |> fillet(convex, 19.6)` → Err（ratio 0.7884）；`box(20,20,19) |> fillet(convex, 9.6)` → Err；`box(40,40,40) |> fillet(convex, 19.2)` → **Ok 且 ratio = 0.800160**（距下限仅 0.02%）。
  - 对照：菱形 R13 实测 **0.886847**（他们引用的 0.887 成立，但**不是**最低合法值）；R40 实测 **0.6606**（208686.622737/315893.903479，与 0.661 一致）。
- 结论：合法的"圆角化/近球形化方块"（全凸选择，r≈0.48–0.5×最小边）被 0.8 下限拒绝；0.8 不是"距最低合法值 10%"，而是**高于**一个实测合法值（0.788）；同时 `INVARIANT_VOLUME_UPPER_FRACTION = 3.0` 允许 300% 过切，却把 21% 的"闭式量不足"判死，方向不对称。`REPORT.md:32-33`、`:183`、`:207-208` 的校准声明与实测相反。

**B2. 把预构建接触判据降级为 WARN 是**不必要的放宽**：收窄后的模型作为硬拒绝不破坏任何既有/合法测试（③-E3），而降级后新放行了一类旧的拒绝请求，且后置实测接不住（band 不触发）。**
- 代码：`evaluator.rs:1261`（`Err(FitDiagnostic::MayNotFit(message)) => report.warnings.push(message)`），收窄模型 `evaluator.rs:1500-1676`。
- 破坏性验证（③-E3）：只把 `report.warnings.push(message)` 改回 `return Err(message)`（**收窄模型保持不变**）后，`-p aether-lang` 的全部 lib 测试（含两条 `rewriter` 伺服阀夹具）**全绿**，`wp_s4_invariants` 仅 R40 一条因"错误文本断言"红（它先拿到 fit 文本）。→ 弦边误杀已由 `is_straight_planar_edge` 收窄独立修掉；**"必须降级否则误杀合法夹具"（REPORT §4.1 第 1/2 点）在收窄后不成立**。
- 降级后的新增放行（默认构建，`box(100,80,50) |> fillet(edges(convex), R)`）：R26 / R28 / R30 / R32 / R35 全部 **Ok**，ratio = 0.950 / 0.932 / 0.897 / 0.861 / 0.810，实测半径 = 请求值，`warnings` 非空但**产品丢弃**。这些正是旧检查（`2·setback >` 面内平行边线距）判"装不下"的类。OCCT 权威件实测：R40 → `Fillet failed: radius=40 does not fit the local geometry`；R26/R30/R35 → OCCT 返回自交结果（体积反而增大），被 OCCT 自身守卫拒绝（`OCCT returned Ok for a self-intersecting fillet; refusing`）。解析内核把它们建成"体积看似合理"的形状，band（0.81–0.95）与半径恒等都不触发。
- 口径说明：这些请求在 **master 上本来也是 Ok**（master 无任何不变量），所以 B2 不是相对 master 的新回归；但本 MR 的论证（"权威拒绝 = 后置实测"、`REPORT.md:107/:192/:215` "只能靠实测 band 兜底"）被实测推翻：band **不**兜这个底，且没有测试/证据证明这些新放行的结果几何有效。修复方向（二选一）：(a) 把收窄模型恢复为硬拒绝（E3 已证明不破坏任何合法测试），弦/曲面边仍不出判决；(b) 证明"重叠圆角"几何合法并补测试/文档，同时改写"band 兜底"的表述。

### 中等项

**M1. 证据/论证文本失准（4 处）**
1. `docs/evidence/waves/WP-S4/REPORT.md:32-33`、`:183`、`:207-208`：0.887× 最低合法、10.9%/21.0% 裕度——被 B1 实测推翻（合法 0.788× 存在）。
2. `docs/evidence/waves/WP-S4/proven_red.json:46`：R40 "after" 文本仍是第二轮 fit 文案（`cannot be built ... needs 80.000 ... below the analytic 0.9x floor`），与终版行为（体积带 0.8×）及终版测试收紧后的断言不一致（该字段的 `fix_commit` 是 `3b5ac70`，属历史记录，但本文件是 MR 的 proven-red 交付物，读者会把它当终版）。
3. `docs/evidence/gate_s/case_change_records/WP-S4-002.json:8,13-14`：变更史写成"解析下限 0.9 -> 0.5 -> 0.8"，与 git 不符。`git show 3b5ac70:crates/aether-lang/src/evaluator.rs` 显示第二轮已是 0.9（解析）/0.7（OCCT）；终版是 0.9→0.8（解析）+ 0.7→0.5（OCCT）。
4. `REPORT.md:93` "occt 8 passed" 与终版 9 passed 不一致（小节旧数字未更新，低影响）。

**M2. `FeatureInvariantReport::warnings` 零测试断言**
- 全仓 `grep "\.warnings"` 在测试里只命中一条文档注释（`crates/aether-lang/tests/wp_s4_invariants.rs:71`）；`coverage_notes` 也无断言。降级后的唯一新行为（"诊断写进 warnings、不阻断"）没有任何测试覆盖，产品响应也不序列化该字段（REPORT §5-4 自认）。即"推理保留为诊断"只在库层可见、未被验证。

**M3. Lead 给的破坏性矩阵与实际承重结构不符（看清 ③）**
- ①"关后置半径恒等 → R40 测试红"：R40 用例确实红，但红的是 **R20 子用例**（自愈缩径被放行，final volume 118.536768）；R40 本身仍被 band 拒绝。真正让 R40 变 Ok 的是 ③-E4（关 band）。
- ③"把 warning 改回 Err → 竖边 R12/链式测试红"：**不红**（两者均绿；只有 R40 因文本断言红）。降级并非"靠放宽断言"才成立，而是**没有必要**（B2 的前提）。

### 低项
- **L1**：被拒特征已分配的 kernel handle 不释放（REPORT §5-5 自认，trait 无 release 语义）。
- **L2**：REPORT/汇报里 `--test-threads=1` 直接跟在 `cargo test` 后是无效语法（真实 cargo 报 `unexpected argument`），实际须写 `-- --test-threads=1`；复跑已按后者。

## ② 判据复跑表

环境：`cd /g/newcad/.worktrees/WP-S4`；`PATH` 加 cargo；`TMP=G:\newcad\target\tmp`；`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S4`；`OCCT_ROOT=…occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；全部 `-j 1`，输出先重定向再读。

| # | 判据 | 命令 | 实测 | 结论 |
|---|---|---|---|---|
| 1 | 三包默认套件（Lead 指定） | `cargo test -j 1 -p aether-lang -p aether-kernel -p aether-mcp` | **40 个 `test result:` 全 `0 failed`**，exit 0 | ✅ 与 REPORT/Lead 声称一致 |
| 2 | occt 不变量 | `cargo test -j 1 -p aether-lang --features occt --test wp_s4_invariants -- --test-threads=1` | **9 passed; 0 failed**，exit 0（含 2 条 occt-only） | ✅ |
| 3 | 7 条默认不变量 | `cargo test -j 1 -p aether-lang --test wp_s4_invariants` | **7 passed; 0 failed**（E1/E3 篡改后恢复重跑复绿） | ✅ |
| 4 | 6 条回归是否真断言 | 读用例 + 上述运行 | 全部是**实测值断言**，非空断言（见 §④ 回归用例清单） | ✅ |
| 5 | fmt | `cargo fmt --all -- --check` | rc=0（无输出） | ✅ |
| 6 | clippy | `cargo clippy -j 1 --workspace --all-targets -- -D warnings` | rc=0（`Finished dev profile`） | ✅ |
| 7 | 40 个 test result 的组成 | 日志逐包核对 | app gold 11、wp_s4 7、wp_s9 9、rewriter 伺服阀 2 等，全 ok | ✅ |
| 8 | Gate-S fast | 未运行（Lead 未要求；REPORT 自述"推理，未修改 Gate-S"） | — | **未验证** |
| 9 | occt 全量门禁（57 target 声称） | 未重跑（仅跑 9 条不变量目标） | — | **未验证** |

回归用例清单（全部真断言，`crates/aether-lang/tests/wp_s4_invariants.rs`）：
- `R40_fillet_is_error_not_silent_shrink`（:77）：断言 Err 文本含 `measured material removal`/`outside the accepted bounds`/`WP-S4`/`S09`；且同一盒 R2/6/10/20 必须 Ok、半径=请求（1e-9）。
- `chamfer_volume_change_sign_is_correct`（:157）：断言方向错误文本 + A03；无孔对照 ΔV = −200.000000（1e-6）。
- `invariant_does_not_kill_concave_fillet`（:209）：断言非全凸、无 volume bound、disabled reason 含 concave/F07、gain=+42.920367；并做"凸选择等量加料必须 Err"的激活对照。
- `legit_vertical_edge_fillet_not_rejected`（:374）：断言 Ok、selected_edge_count=4、实测 4 个半径=12（1e-9）、volume_bounds 有值、ΔV<0、`feature_invariants.len()==1`。
- `chained_fillet_different_radii_ok`（:433）：断言 3 snapshots、2 份报告、step1 半径=6、step2 新增半径含 2、两步 ΔV<0。
- `concave_fillet_on_L_shape_occt_ok`（:500，occt）：断言 gain = 10·36·(1−π/4) = **+77.256661**（相对 1e-6）。
- 另有 `invariant_does_not_kill_concave_fillet_occt_end_to_end`（:338）、`degraded_success_skips_magnitude_bound_but_keeps_sign`（:533）、`slanted_face_fillet_not_rejected`（:602）。

其余核查：
- **写范围**：`git diff --name-only 92d26d4...HEAD` 仅 `aether-lang/evaluator.rs` + 新测试 + `aether-app` gold 测试 + `aether-mcp`（`server.rs` 仅 `mod tests`、`wp_s9_honesty.rs`）+ 证据/文档 → 在 Lead 允许的范围内；**未动契约/kernel/gate_s 工具**。
- **测试数量与 skip**：三个被改测试文件的 `#[test]` 数 md5=同 master（11/9/8），无 `#[ignore]`/`should_panic`/删除。
- **既有期望值变更**：`ledger.jsonl` 3 条 WP-S4（D-027 ×2 + 第三轮 gold_04 消息路径）、`case_change_records/WP-S4{,-002}.json` 均在；D-027 追认在 `docs/evidence/waves/LEAD_DECISIONS.md:125` 属实；无容差放宽。
- **跨 WP 适配（mcp `wp_s9_honesty.rs`）**：把 WP-S9 的 `health_audit_flags_52pct_shrink` / `fillet_radius_reduction_is_flagged` 从"期望 supported:false 载荷"改为"接受 JSON-RPC 显式拒绝"，仍断言拒绝文本点名 fillet/radius。这是 WP-S4 先拒绝、S9 审计看不到 −52% 快照的必然结果，D-023 口径（S09 产品层保持 open）下**可接受**；但它确实把 S9 的"−52% 审计"覆盖换成了"拒绝路径"，**建议 WP-S9 owner 复核**（不是本 MR 的阻塞）。
- **R40 对 register S09 核心症状（−52% 静默缩径）的覆盖**：成立——错误文本点名实测值/闭式量/带；E4 证明关掉带后 R40 以 −52.17% 静默成功，说明该覆盖是这条 hunk 撑着，不是别的东西。

## ③ 破坏性验证记录

每次只改一处 `crates/aether-lang/src/evaluator.rs`，跑完 `git checkout -- crates/aether-lang/src/evaluator.rs` 恢复（恢复后 7 passed 已复跑）。

| # | 篡改 hunk | 实测 | 结论 |
|---|---|---|---|
| E1 | `evaluator.rs:1301` `if op == "fillet" && !result_faces.is_empty()` → `if false && …`（关后置半径恒等） | `R40_fillet_is_error_not_silent_shrink` **FAILED**：红在 **R20 子用例**（`fillet(radius = 20mm) on a 10 mm cube` reported success, final volume **118.53676833019962** = 审计基线 −88%）；R40 仍 Err（band） | 半径恒等是 R20 自愈缩径（D-024 降级路径）的**唯一**承重检查；E1 不证明 R40 依赖它 |
| E2 | `evaluator.rs:1383` `if delta > volume_noise_tolerance` → `if false && …`（关体积方向） | `chamfer_volume_change_sign_is_correct` **FAILED**：错误变成 `measured material removal is -9.034315 … outside [100,600]`（band 兜住，仍是 Err），测试红在"方向文本"断言 | 方向检查在闭式可校准时有 band 兜底；它的独立承重场景是闭式不可校准 + 诊断文本 |
| E3 | `evaluator.rs:1261` `report.warnings.push(message)` → `return Err(message)`（收窄模型恢复硬拒绝） | `-p aether-lang` lib 测试（含 `rewriter::tests::test_parse_and_eval_aerospace_servo_valve` / `test_incremental_dag_cache_hit_ratio`）**全 ok**；`wp_s4_invariants` **6 passed; 1 failed**（仅 R40，红在"必须 measured removal 文本"）；竖边 R12、链式 6+2 **均绿** | **降级不是修复弦边误杀所必需**（收窄已修）；③ 的预期"竖边/链式变红"不成立 |
| E4 | `evaluator.rs:1478` `if removal < lower \|\| removal > upper` → `if false && …`（关体积带） | `R40_fillet_is_error_not_silent_shrink` **FAILED**：`fillet(radius = 40mm) … must be an explicit error, but the evaluation reported success … final volume Some(191313.3772625807)`（−52.17%，与审计基线逐位一致） | 体积带是 **R40 的承重 hunk**（半径检查对 R40 无效：内核把面注解成 40） |
| 恢复 | `git checkout -- crates/aether-lang/src/evaluator.rs`；删除全部临时探针 | `wp_s4_invariants` **7 passed; 0 failed**；`git status` 干净（除本 REVIEW.md） | ✅ |

## ④ 问题清单（按严重度，文件:行号）

1. **【阻塞】解析体积带 0.8 下限误杀合法近半跨圆角** — `crates/aether-lang/src/evaluator.rs:1031,1478`。证据：`box(10,10,10)+fillet(convex,4.9)` 本分支 Err（ratio 0.7884），master Ok、OCCT 权威件 Ok（removal 460.751237）；`box(40,40,40)+19.6` 同 Err；`40³+19.2` Ok 且 ratio=0.800160（距下限 0.02%）。`REPORT.md:32-33,183,207-208` 的"0.887 最低/10.9% 裕度"不成立。
2. **【阻塞】预构建接触判据降级 WARN 是不必要的放宽，且新放行类后置实测接不住** — `evaluator.rs:1261,1500-1676`。证据：E3（收窄模型硬拒绝不破坏任何合法测试）；R26/R28/R30/R32/R35 在 50 mm 板上 Ok（ratio 0.81–0.95，半径=请求，warning 被产品丢弃），而 OCCT 权威件判这些请求不可行（R40 `does not fit`，R26/30/35 自交被其守卫拒绝）；`REPORT.md:107,192,215` 的"实测 band 兜底"被推翻。
3. **【中】校准/证据文本失准** — `REPORT.md:32-33,93,183,207-208`；`proven_red.json:46`（R40 after 仍是第二轮 fit 文案与 0.9 底线）；`case_change_records/WP-S4-002.json:8,13-14`（0.9→0.5→0.8 变更史错误）。
4. **【中】降级后的 `warnings` 诊断零测试、零产品可见性** — `evaluator.rs:1119`（字段）、`:1261`（唯一写入点）；测试无 `.warnings` 断言；REPORT §5-4 自认产品响应未序列化。
5. **【中】证据链小瑕疵** — REPORT §2 第 8 行/§4.1 第 5 点的 occt 命令写法无效（须 `-- --test-threads=1`）；REPORT:93 "8 passed" 与 9 passed 不一致。
6. **【低】被拒特征 handle 不释放** — `evaluator.rs:2001,2020`（`apply_fillet/apply_chamfer` 成功后不变量 Err，handle 留存；trait 无 release）。
7. **【低】跨 WP 覆盖转移未由 S9 owner 确认** — `crates/aether-mcp/tests/wp_s9_honesty.rs:76-100,291-310`（本 MR 内合理，但 S9 的 −52% 审计覆盖被替换成拒绝路径）。

## ⑤ 未验证 / 无法验证

- **Gate-S fast 未跑**：`lie_count`、`C-SILENT-fillet_too_big`、`C-AUDIT-S12-health-r40` 的实际变化只有 REPORT 的"推理"；未调用 `tools/gate_s/run.py`。
- **occt 全量门禁未重跑**：只跑了 `wp_s4_invariants`（9 passed），REPORT 声称的"57 个 test target 全 ok（`--test-threads=1`）"与"默认并行会 `STATUS_HEAP_CORRUPTION`"未独立复核。
- **R26–R35 解析结果是否几何有效未证明**：只观测到"体积合理、半径注解=请求、band 通过、OCCT 判不可行"；没有对重叠面/自交做几何核验。B2 的定性（放宽 vs 合法新语义）需要 Lead/作者给证据。
- **OCCT 后端上的 R40 类谎未覆盖**：`AutoKernel` 对解析基体把 fillet 路由回解析内核（探针显示 R40 在 occt 构建下错误文本与默认构建逐字相同），真正的 OCCT rolling-ball 凸圆角路径（OCCT-owned base）未构造 R40 级用例；OCCT 下限 0.5 的判别力未实测。
- **横/纵向 HTTP/MCP 端点级复现未做**：B1/B2 用 `parse+evaluate`（产品同一求值路径）与 `OcctKernel` 直接调用证明，未再经 `/api/evaluate` 或 MCP `aether_apply_code_patch`。
- **"同侧面平行边"（非对边）是否会造成收窄模型假阳性未表征**：收窄模型只按切线方向平行 + 面内距离判定，不区分两边的接触带是否相向；未构造该几何。
- **Linux/CI 未验证**（本机 Windows/MSVC + OCCT prebuilt）；浮点容差跨平台未测。
- 独立探针 `crates/aether-lang/tests/zz_audit_probe*.rs`、`crates/aether-kernel-occt/tests/zz_audit_probe.rs` 均为审查临时文件，已删除；本轮全部破坏性改动已 `git checkout` 恢复；最终 `git status` 仅本 REVIEW.md 被修改（且为追踪文件），产品代码/测试零残留。

---

# 第四轮处置（终审意见的闭环；`task/WP-S4` 终版树）

> 对象：第四轮修复提交 `7f30e31` + `git merge master`（`79b76c8`）；原始输出见
> `raw/round4_b1_b2_red.txt`、`raw/round4_b1_measured.txt`、`raw/round4_after_fix_workspace_default.txt`、
> `raw/round4_occt_invariants.txt`、`raw/round4_app_golden.txt`、`raw/round4_merge.txt`。

| 终审项 | 处置 | 实测 |
|---|---|---|
| **B1 体积带 0.8 全局下限误杀合法近半跨圆角** | **不调数值**：体积带资格化（全凸 + 选中边两两不共享角点 + 全为直线平面-平面且无自由曲面 + fillet 半径恒等可执行）；不满足 → `band:not_applicable(<原因>)`，不做量级判定 | `box(10) R4.9` -> Ok，去料 487.473679（0.788391×），12 个半径=4.9，bbox 逐位保持，`band:not_applicable(contact overlap)`；`box(40) R19.6`、`box(10) R5.0` 同 Ok；OCCT 权威件 Ok（review 实测 removal 460.751237） |
| **B2 收窄模型降级 WARN 是不必要放宽** | 收窄模型（`is_straight_planar_edge`）**恢复硬 Err**；降级撤销 | R26/R28/R30/R32/R35（50mm 板）全部 `Err "cannot be built ... in the face plane"`；`-p aether-lang` 含两条伺服阀夹具全绿；破坏性验证（只改回 Err）无合法测试变红 |
| **R40 的新结构证据** | 新增 `extreme_face_shortfalls`：切点式去料不能把实体从输入极端平面面剥离；对输入 bbox 极值由平面面承载的方向，要求结果 bbox 仍达到同一坐标 | R40 结果 bbox y `0..80` -> `6.213203..73.786797`（内缩 6.213203 mm，双向）-> `Err "bounding box detached ... extreme planar face plane(s)"`；合法 `box(10) R4.9` 六向 bbox 逐位保持；梯形 R51/菱形 R13 仅在无极端平面面的 x/y 向收缩（z 向 cap 面保持）故不误杀 |
| **M1 证据文本** | REPORT 全量重写（§4.1 改为第四轮纠错论证；删除"最低合法 0.887×/10.9% 裕度"说法并更正为 0.7884×/0.7766×）；`proven_red.json` R40 after 文本改为终版行为；`case_change_records/WP-S4-002.json` 的历史数值叙述更正并标记 superseded，新增 `WP-S4-003.json` | 见 `REPORT.md` §2/§4.1、`proven_red.json`、`case_change_records/WP-S4-00{2,3}.json` |
| **M2 `warnings` 零测试/零产品可见** | 第三轮的 `FeatureInvariantReport::warnings` 字段删除（恢复硬 Err 后无生产者）；新增 `band:not_applicable` 原因断言（`R40` 合法环、`slanted`、`legal_half_span`）与结构证据回归 | 全部在 `wp_s4_invariants.rs` 有非空断言 |
| **M3 破坏性矩阵** | 接受：降级不必要（E3 复现）；R40 的真正承重已由硬接触门 + 结构证据接替；band 仅资格内兜底 | 见 `raw/round4_b1_b2_red.txt` |
| **证据链小瑕疵（L2/`--test-threads=1`）** | 本报告所有 occt 命令写作 `-- --test-threads=1`；§2 行 9 的"8 passed"历史数字已更新为终版 12 passed（历史轮保留说明） | `REPORT.md` §2/§4.1 |
