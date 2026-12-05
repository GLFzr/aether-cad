# WP-S6 独立审查报告（参数校验 S07/S08/S14 + Lead 批准扩范围）

- 审查对象：`task/WP-S6`（worktree `G:/newcad/.worktrees/WP-S6`），HEAD `e41154c3482a4d27c004635a45da707c38821d8a`
- 声明的基线：`0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`（master 分叉点）
- 审查时 master：`5a643004e4a6c2325e483412a1b287ac1a158d3e`（已在本 WP 分叉后继续并入 WP-S3 等；任务书所述 bd767e2 已过期）
- 审查方式：独立无记忆审查代理；只读代码/证据 + 独立复跑 + 文件级破坏性回滚（回滚后已全部还原，`git status` 干净，HEAD 未变）。本文件是审查期间唯一新增文件，未提交。
- 环境：cargo 1.99.0 `-j 1`，`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S6`（lang/kernel/mcp）与 `.../WP-S6-occt`（occt，`OCCT_ROOT` 按任务书）。审查用临时 harness/日志全部放在 `G:/newcad/target/tmp/`（仓库外）。

## ① 判定

**有条件可信**。产品代码改动命中根因、层级正确、不是“只改错误信息”，9 条声明判据（7 必需 + 2 扩范围）全部独立复跑为绿，另 2 条附加判据（linear_pattern / chamfer）亦绿，且逐条做了回滚变红验证；夹具改动经静态逐行核对 + 独立求值比对证明只动 `param`/`@param` 声明、几何逐位不变；两个生成器的 `--no-dedupe`/去重后输出均与本仓 tracked 文件逐字节一致；台账 10 行与 8 个夹具的 10 处改动一一对应。

**合并前条件（3 条，见 ④ P1/P2）**：
1. **台账文件与 master 是 add/add 冲突**：master 已在 `docs/evidence/baseline_changes/ledger.jsonl` 写入 2 行 WP-S3 记录，而本分支把同一路径当**新文件**只写了 10 行 WP-S6 记录。`git merge-tree` 预演确认 `added in both`。合并前必须 rebase 并把 10 行**追加**在 WP-S3 两行之后（12 行），否则会覆盖丢失 WP-S3 台账（台账 README 声明它是唯一合法出口、只增不改）。
2. **`docs/evidence/gate_s/case_change_records/WP-S6.json` 停留在批次 3 状态、与 HEAD 自相矛盾**（详见 ④ P1）。需按 HEAD 更新（或明确标注“批次 3 历史段”），否则合并审计会被误导。
3. **解析内核 `create_cylinder` 的负 height 仍是静默负体积**：analytic 后端 `Ok` 返回 signed volume 为负的实体，而 OCCT 后端把负 height 当作合法反向实体；`REPORT.md:142` 的“两后端一致性优先”依据不成立（详见 ④ P2）。DSL 层已拒绝，故不影响 S15 判据本身；但要么修掉（拒绝负 height 或 analytic 实现反向），要么在 REPORT/台账里改成“已知残余 + 后端不一致”，不能保留错误结论。

### ①.1 根因与层级判定（任务 1）

| 判据/修复 | 生效点（文件:行号） | 层级判断 | 是否真修（非仅改文案） |
|---|---|---|---|
| pattern 计数越界 | `crates/aether-lang/src/evaluator.rs:413`（`pattern_count`）、`:815`、`:842-843`；原 `.clamp` 已删除 | evaluator：夹取原本就在这里，删夹取+上限校验是同层正确修法 | 是：48→Err，32 仍 OK |
| 负/零尺寸 | `crates/aether-lang/src/evaluator.rs:387-410`（正/非负尺寸助手，box/extrude/revolve/sweep/cylinder/boolean/counterbore/pattern/rib/fillet/chamfer/shell/sheetmetal/loft 入口全部接入）；`crates/aether-kernel/src/tessellator.rs:155-165`（create_box）、`:176-198`（create_cylinder）、`:220-228`（extrude_polygon）；`crates/aether-kernel-occt/src/primitives.rs:14-25` | 三层（DSL / 内核 trait 入口 / OCCT 后端）；`make_box_brep` 不可失败，守卫只能放 trait 入口，合理 | 是：基线 `-400000` 负体积 Ok → 现 Err；正向 400000 mm³ 回归不变 |
| thread="M8" | `crates/aether-lang/src/evaluator.rs:449-478`（`build_drill_tool`，删除 M4…M12 静默降级表） | evaluator：thread→直径的静默映射本来就在 DSL 语义层 | 是：基线 M8 静默做 9mm 光孔，现 Err + 替代路径提示 |
| 未知单位 | `crates/aether-lang/src/lexer.rs:300-317`（`parse_unit_suffix` 返回 `Result`），调用点 `:103/:161` | lexer：单位后缀是词法问题，正确 | 是：`10furlong` 基线按 Dimensionless/mm 通过，现解析错误 |
| 重名参数 | `crates/aether-lang/src/evaluator.rs:20-38`（`validate_module_params`），`:112` 求值前调用 | evaluator：参数环境在此构建（旧 last-wins 也在此），正确；parser 仍接受重名（`aether_inspect_ast_and_params` 仍可见），属可接受折中 | 是：基线静默覆盖，现 Err |
| @param min/max | `crates/aether-lang/src/parser.rs:165-166,174-184,199-200`（`min_declared/max_declared`）+ `crates/aether-lang/src/ast.rs:21-28` + `evaluator.rs:40-66` | parser 只记录“是否显式声明”，evaluator 强制；裸 `param` 的合成界保持 UI 提示，避免误伤 `param base_z = 0.0mm`，判断正确 | 是：越界默认值基线静默通过，现 Err（含 min≤max、有限性检查） |
| 非 ASCII 标识符 | `crates/aether-lang/src/lexer.rs:248-258` | lexer 正确，**但基线本就拒绝**（只报 `Unexpected character 'é'`），本修复只改诊断质量 | **否（诊断改进）**：行为未变，见 ④ P3-1 |
| rollback 越界 | `crates/aether-mcp/src/tools.rs:653-699`（`requested.min(last)` → `tool_unsupported` + 请求值 + 合法区间），测试迁移 `crates/aether-mcp/src/server.rs:275,346-356,833-863` | MCP 工具参数处理层正确；`tool_unsupported` 是本仓 52 处沿用的显式拒绝约定 | 是：基线 9999 静默夹取 Ok，现 `supported:false/status:"unsupported"` 且带范围 |
| chamfer safe_d | `crates/aether-kernel/src/healing.rs:59-85`（删除 `min(requested, max_safe*0.95)`） | 内核几何可行性（相邻面跨度）只能在内核算，正确 | 是：基线 48→静默缩到 46.55 仍成功，现 Err |
| OCCT 盒子负 extent | `crates/aether-kernel-occt/src/primitives.rs:14-25` | OCCT 后端入口（`Solid::cube` 会反向挤出负体积），正确 | 是：基线 `create_box(-100,…) -> Ok`，现 Err |

结论：除 `non_ascii_ident_is_error`（诊断类，已自述）外，其余全部是行为变化，未发现“只改错误信息/夹具/测试来制造绿色”的假修。

## ② 判据复跑表（本审查独立执行）

| # | 判据 | 命令（均 `-j 1`，对应 target dir 见上） | 实测 | 结论 |
|---|---|---|---|---|
| 1 | `pattern_count_over_32_is_error` | `cargo test -p aether-lang --test wp_s6_param_validation pattern_count_over_32_is_error -- --exact` | 1 passed / 0 failed，exit 0（13.60s，`count=32` 合法回归在内） | 通过 |
| 2 | `negative_dimension_is_error` | 同上，测试名替换；另 kernel 孪生 `kernel_primitive_negative_or_zero_extent_is_error` | 1 passed / 0 failed，exit 0；kernel 孪生 1 passed | 通过 |
| 3 | `thread_is_rejected_with_hint` | 同上 | 1 passed / 0 failed，exit 0 | 通过 |
| 4 | `unknown_unit_is_error` | 同上 | 1 passed / 0 failed，exit 0 | 通过 |
| 5 | `duplicate_param_is_error` | 同上 | 1 passed / 0 failed，exit 0 | 通过 |
| 6 | `param_bounds_enforced` | 同上 | 1 passed / 0 failed，exit 0（含 in-range 回归） | 通过 |
| 7 | `non_ascii_ident_is_error` | 同上 | 1 passed / 0 failed，exit 0（注意：判据性质见 ④ P3-1） | 通过（判据语义需 Lead 确认） |
| 8 | 扩范围 `rollback_out_of_range_is_error` | `cargo test -p aether-mcp rollback_out_of_range_is_error`（该测试在 `server::tests` 模块，加 `--exact` 会 0 filtered，REPORT 命令正确） | 1 passed / 0 failed，exit 0 | 通过 |
| 9 | 扩范围 OCCT `negative_or_zero_box_extent_is_error` | `cargo test -p aether-kernel-occt --features occt negative_or_zero_box_extent_is_error -- --exact` | 1 passed / 0 failed，exit 0 | 通过 |
| 10 | 附加 `linear_pattern_count_over_16_is_error`、`chamfer_safe_d_silent_shrink_is_error` | 同上对应包 | 各 1 passed / 0 failed | 通过 |
| 11 | 三条套件 | `cargo test -p aether-lang -p aether-kernel`；`cargo test -p aether-mcp`；`cargo test -p aether-kernel-occt --features occt` | **72 / 29 / 64 passed，0 failed，全部 exit 0**（与 REPORT 一致） | 通过 |
| 12 | fmt / clippy | `cargo fmt --all --check`；`cargo clippy -p aether-lang -p aether-kernel -p aether-mcp --all-targets -- -D warnings`；occt 同 | fmt exit 0；clippy 均为 `Finished`（-D warnings 无告警） | 通过 |
| 13 | 夹具几何零变化（REPORT §2 #13/#14） | 本审查用独立 harness（非仓库内，见 ⑤）对 8 个改动夹具分别用**基线构建**与**S6 构建**求值，比较几何摘要 | 8/8 OK；snapshot 数 9/55/55/55/30/42/57/57（与 REPORT 一致）；**旧文本 vs 新文本、基线构建 vs S6 构建，几何摘要全部相同** | 通过（独立复现） |
| 14 | 生成器可复现 | `python docs/evidence/independent_audit/tools/build_asm.py [--variant …] <tmp>`；`python docs/challenge_exam/tools/gen_gbx_asm.py --variant … [--no-dedupe] --out <tmp>` | 5 个 tracked 夹具逐字节一致；`--no-dedupe` 与 0f8e5cc blob 逐字节一致；同名不同声明 → SystemExit | 通过（独立复现） |

判据外的独立抽查：
- **基线语义探针**（用仓库既有 `target/wt/WP-S10-baseline` 的 pre-S6 rlib 编 harness）：`thread="M8"`、`count=48`、重名 param、`box(dx=-100)` 在基线全部 Ok（负体积 -400000），在 S6 构建全部 Err —— 证明这些判据不是恒真测试。
- **夹具差分**：`git diff 0f8e5cc...HEAD -- 'docs/**.aether'` 共 8 文件，除 `param`/`@param` 行外**0 行改动**（32 行删除 = 28 行逐字重复声明 + 4 行声明值替换；4 行新增 = 替换后的声明）。被删的重复声明全部与保留声明逐字相同（GBX 三个 `joint_*` 仅尾注释差异，去重规则明确“注释忽略”）。静态扫描（122 个 `.aether`）显示旧版 8 文件命中 26 条问题（22 条重名 + 4 条越界），HEAD 版 0 条。
- **模型语料回归**：`docs/challenge_exam/models` + `docs/evidence/independent_audit/models` 共 48 个夹具，基线 vs S6 构建求值状态 **0 变化**、snapshot 数 **0 变化**（唯一失败 `probe_shell_housing.aether` 两侧同样失败，属既有缺陷探针）。
- **台账对应性**：`ledger.jsonl` 10 行 ↔ 8 文件 10 处逻辑改动（gbx45_shaft 1、htc180_asm_inj2 2、htc180_base_gw3 1、p_inter_asm_simple 2、htc180_asm 1、htc180_asm_inj 1、asm_interference_nominal 1、asm_interference_injected 1），无漏记无多记。
- **既有断言变更**：全 diff 中既有测试只改 1 条（`server::tests::test_dispatch_17_real_tools_structure`），无删除/`#[ignore]`/放宽容差；该测试改用合法 `step_index=1` 后断言更具体（requested/active/step_count/clamped=false），越界行为另立新测试；**本审查把 `tools.rs` 回滚到基线后该结构性测试仍绿**，证明迁移没有“靠降级断言掩盖”，是合理迁移而非造绿。

## ③ 破坏性验证记录（回滚修复 → 变红 → 还原 → 复绿）

采用“整文件回滚到基线”的方式（比单 hunk 更强：等价该文件未修），每次还原用 `git checkout HEAD -- <file>`；还原后套件复绿；全程未提交，最终 `git status` 干净。

| 轮次 | 回滚文件（→0f8e5cc） | 变红的测试（输出摘要） | 还原后 |
|---|---|---|---|
| 1 | `crates/aether-lang/src/evaluator.rs`、`lexer.rs` | `wp_s6_param_validation`：7 failed / 1 passed（exit 101）。红：pattern、linear、thread、unknown_unit、duplicate、param_bounds、non_ascii（`must be an explicit error, but the evaluation reported success` / 非 ASCII 缺 ASCII 规则）；`negative_dimension` 仍绿——因内核层守卫仍在，属“防御在深度”，第 2 轮再证 | 重跑该文件全绿 |
| 2 | `crates/aether-kernel/src/tessellator.rs`、`healing.rs` | kernel 测试 0 passed / 2 failed（`a non-positive box extent must be an explicit error: 1`；`an oversized chamfer distance must be an explicit error: 2`）；同时 lang `negative_dimension_is_error` 在 kernel 断言处变红（exit 101） | 重跑全部绿 |
| 3 | `crates/aether-mcp/src/tools.rs` | `rollback_out_of_range_is_error` 1 failed（panic 在 server.rs:839：越界必须显式错误）；`test_dispatch_17_real_tools_structure` 仍绿（见 ② 结论） | 重跑绿 |
| 4 | `crates/aether-kernel-occt/src/primitives.rs` | `negative_or_zero_box_extent_is_error` 1 failed（OCCT 基线 `create_box(-100,…) -> Ok`） | 重跑 occt 套件 64 passed |
| 收尾 | 全部还原 | — | `cargo test -p aether-lang -p aether-kernel` 72 passed/0 failed；mcp rollback 绿；occt 64 passed/0 failed；`cargo fmt --all --check` exit 0；clippy 两构建均 `Finished` |

覆盖 11 个可执行测试（7 必需 + linear + chamfer + rollback + OCCT），远超“至少 3 条”的要求；每条都确认“回滚即红”，不存在恒真测试。

## ④ 问题清单（按严重度，文件:行号）

**P1（合并阻塞，文档/台账）**
1. `docs/evidence/baseline_changes/ledger.jsonl:1-10` 与 master 的 `docs/evidence/baseline_changes/ledger.jsonl` **add/add 冲突**（`git merge-tree $(git merge-base master HEAD) master HEAD` 输出 `added in both`；我们的 10 行 vs master 的 2 行 WP-S3 记录）。合并时必须 rebase 后追加为 12 行；当前形态若被“取一边”合并会丢掉 WP-S3 台账。另：任务书 assumed master=bd767e2，实查已到 `5a64300`。
2. `docs/evidence/gate_s/case_change_records/WP-S6.json` 混批次且与 HEAD 矛盾：
   - `:49` “本次…未改生成器…当前仍有 4 个 composite 夹具受重名参数影响” —— HEAD 已由生成器去重并重生成，语句为假；
   - `:32` `htc180_asm_inj2` 的 `after_sha256=0d961da…` 是**批次 3 内容的 CRLF 哈希**，与 HEAD 文件（LF 哈希 `c33e255…`，同文件末尾 `generator_upgrade` 段自述）不一致；
   - `:91` “仅两个 composite 夹具的文件字节发生变化” —— HEAD 实际 8 个夹具变更、4 个 composite 被重生成；
   - 文件内哈希基准混用 CRLF（批次 3，受本机 `core.autocrlf=true` 影响）与 LF（批次 4，生成器 `newline="\n"`）且未注明基准，复核者无法直接对比 git blob。

**P2（中危，产品代码/报告结论不实）**
3. `crates/aether-kernel/src/tessellator.rs:176-198`：`create_cylinder` 只拒绝 `height==0`，**负 height 仍 `Ok` 且生成 signed volume 为负的实体**（本审查探针：`create_cylinder(10,-50,…) -> Ok volume=-15643.45`，watertight 警告 `signed_vol=-15643.45`）。而 `crates/aether-kernel-occt/src/primitives.rs:66-70` 明确把负 height 反向成合法实体（`volume=+15707.96`，与正 height 相同）。`REPORT.md:142` 声称“负 height=反向…两后端一致性优先”对 analytic 不成立：analytic 既没有方向约定，产物是负体积静默错件；`AutoKernel::create_cylinder`（`crates/aether-kernel/src/auto_kernel.rs:428-448`）会先走 analytic 成功路径，故跨后端不一致。DSL 层（evaluator `positive_dimension`）已挡住，S15 判据不受影响，但这是同类 S15 静默错误在 public kernel trait 上的残留，且报告理由错误。处置二选一：拒绝负 height（与 evaluator 一致）或在 analytic 实现真正的反向实体；并改 REPORT 措辞/在台账登记残余。

**P3（低危）**
4. `non_ascii_ident_is_error` 是**诊断改进而非行为修复**：基线已拒绝非 ASCII（`raw/proven_red_non_ascii_ident_is_error.txt`：`Unexpected character 'é'`），测试的 proven-red 只红在“必须写明 ASCII 规则”这一句。判据名 `is_error` 与 D-003 “非 ASCII 标识符 Err”的字面语义不符；REPORT §5.4 已自述并建议降级 register，但合并记录里应显式接受，否则若 Gate-S 补录一条“拒绝非 ASCII”用例，它在基线也是 PASS（非判别性用例，不构成产品级 proven-red）。
5. `@param` 边界语义两个洞（均未被判据覆盖）：`crates/aether-lang/src/parser.rs:174-184` 只取 `Expr::Number` 的数值、**丢弃注解单位**（`min = 5cm` 会被当 5mm；REPORT §5.3 已自述）；且非字面量（如 `min = 2 * 5`）会让 `min_declared` 保持 false → 声明界**静默不生效**，与“显式声明的界必须强制”的语义相悖（REPORT 未提）。
6. 证据不可复跑：`docs/evidence/gate_s/case_change_records/WP-S6.json` 的 `geometry_evidence.command`/`proof_command` 指向 `--test wp_s6_fixture_geometry_proof`、`wp_s6_composite_fixture_proof`，但 `crates/aether-lang/tests/` 只有 `wp_s6_param_validation.rs`（harness 从未提交，REPORT §5.1 自述“运行后删除”）。结论本身经本审查用独立 harness 复现为真，但按四件套标准证据应可复跑；建议把 harness 落到 `docs/evidence/waves/WP-S6/tools/`。
7. 误导性错误文本：`crates/aether-lang/src/evaluator.rs:465-467` 对 `diameter` 先除 2 再校验，`drill_hole(diameter = -10)` 报 “argument 'diameter/radius' … got -5”，报的是半径而非用户输入。同类：`counterbore` 的 `cbore_diam`/`bore_diam`（`:797-800`）。不影响判据，属 UX。
8. `docs/evidence/baseline_changes/ledger.jsonl` 的 `rel_delta` 写成整数 `0`，README 要求“科学计数”（如 `0.0e0`）；`docs/evidence/gate_s/case_change_records/` 是仓内新目录（master 无既有 schema/记录），格式无对照物，Lead 需确认接受。

**正向确认（无问题）**：无测试删除/`#[ignore]`/放宽容差；唯一既有断言变更是 D-003 授权的夹取断言迁移；未触碰 `aether-contracts`/`Cargo.toml`/`Cargo.lock`/`tools/gate_s/**`；产品代码改动文件与候选写作用域完全一致（lang/{evaluator,lexer,ast,parser}、kernel/{tessellator,healing}、mcp/{tools,server}、kernel-occt/primitives、两个新测试文件）；3 个 docs 提交经 `git show --name-only` 确认只动 `docs/`；无新增静默降级（新增全部是显式拒绝）。

## ⑤ 未验证处（不猜）

1. **基线套件计数 62/28/63**：仅核对了分支自带 `raw/baseline_test.txt`（62 ok）与增量算术（+10/+1/+1 = 现测 72/29/64 全部吻合），未重建 0f8e5cc 基线 worktree 跑原生套件。
2. **全工作区门禁**：`cargo test --workspace`（含 `aether-app`）、`cargo test -p aether-app --features occt` 未跑（不在本 WP 规定命令内）。已做替代证据：静态扫描全部 `.aether` 无未知单位/重名/越界默认值/零负尺寸字面量；`aether-app` 内嵌示例参数在声明界内；48 个模型夹具基线/现构建求值状态 0 差异。
3. **Gate-S fast/full**：`tools/gate_s/` 在 0f8e5cc 上不存在（master 后加），本分支无法运行；D-009 说 W1 收尾统一补录，故 `lie_count` 影响、`case_change_records` 格式是否被 Gate-S 采信均未验证。
4. **全 122 个 `.aether` 语料求值扫描**：`deep_test` 部分模型求值过慢（约 12 分钟仅跑完基线侧 82/122，已终止），改为 48 个模型目录夹具全量扫描；`docs/evidence/deep_test/**` 未做运行期回归（其模型不被 cargo 套件引用，仅 deep_test 的 Python harness 用）。
5. **`--features occt` 下的 aether-mcp / aether-app**：未跑；`rollback_out_of_range_is_error` 本身是 `cfg(not(feature="occt"))`，occt 特性下不执行（与 mcp 既有测试门控方式一致）。
6. **REPORT 原 harness 的“完整表示哈希”**：原 harness 已删除，无法复跑其口径；本审查改为“几何字段摘要（volume/area/com/bbox/watertight/mesh/faces/edges/healing，排除 span 与 wall-clock）”，结论一致但口径不同。
7. **proven-red 的批次 2 做法**：REPORT 自述“测试文件来自修复提交、生产源 checkout 回 0f8e5cc”，本审查用相同思路做了独立回滚验证（③），但未逐一重放其 12 份 raw 日志的每条命令。
8. **Excel/GUI 侧**：前端 `apps/workbench-ui` 的界面行为（参数滑杆 min/max 显示、rollback UI 对 `clamped:false` 的消费）未运行验证，仅做了代码检索（UI 自身 clamp 到 min/max，与新校验相容）。
