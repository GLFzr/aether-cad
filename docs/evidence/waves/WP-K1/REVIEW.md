# WP-K1 独立审查报告（审查代理 rev-k1，无项目历史记忆）

- **审查对象**：分支 `task/WP-K1` @ `24d0121`（base `29ec799`，merge-base 一致）；母仓 master @ `dca095a`。
- **审查方式**：读代码判根因 → 逐条复跑判据 → 逐个修复 hunk 临时回退做破坏性验证 → `git checkout` 恢复。
  **未修改/未提交任何代码或测试**；审查结束时 `git status --porcelain` 为空，`git diff` 为空（本文件除外）。
- **环境**：Windows / MSYS2 Git Bash；cargo+rustc 1.99.0；`-j 1`；默认套件 `CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K1`；
  `--features occt` 命令复用作者已有缓存 `G:/newcad/target/occt-feat-wp-k1`（同一 commit、同一源码，避免重新编译 OCCT 依赖）；
  `OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`。审查复跑日志在会话临时目录
  `G:/newcad/target/tmp/review_k1/`（未入库）。

## ① 判定

**可信（0 阻塞项）。** 两条声称判据全部复跑通过（4 / 2 / 2 passed），REPORT 的 57/66/75 数字属实；
把 4 个修复 hunk 分别临时回退，**交付版**测试对应变红（exit 101），恢复后复绿；未发现放宽断言、删测试、
跳过测试、越界改产品/契约或新增静默降级。两处"半覆盖"确在 WP-K1 的授权写范围/契约冻结范围之外，报告也明确
不宣称 A10/R05 整体修好（`REPORT.md:36`）。

非阻塞问题 6 条（见 ④），其中需 Lead 知悉/决策 2 条：
(a) proven-red 原始日志采集时的测试版本与交付版不一致（结论已由本次破坏性回退独立证明）；
(b) case_change_record 的"授权依据"引用了一段 plan 中不存在的文字（实际依据是 V3 §5.2.1）。
文档过时（契约"实现现状"）记录但按任务要求不判不可信。

## ② 逐条判据复跑

### 2.0 代码判根因（任务第 1 项）

1. **三类判定是真的三分，不是长度阈值一刀切。**
   - 解析后端 `crates/aether-kernel/src/selector.rs:143-183` `classify_edge`：先按有限性 → `Degenerate`
     （`length_mm <= 1e-9` 或切向模长 <= 1e-12，`:156-159`）→ 零弦长有效曲线（闭环圆）= `NonStraight`
     （`:161-166`）→ `|length - chord|` 超相对容差（圆弧）= `NonStraight`（`:167-171`）→ 切向与弦不共线
     = `NonStraight`（`:172-176`）→ 存储中点偏离弦中点（弧/样条）= `NonStraight`（`:177-181`）→ 否则 `Straight`（`:182`）。
   - OCCT 后端 `crates/aether-kernel-occt/src/selector.rs:861-920` `classify_edge_straightness`：先 `Degenerate`
     （曲线长/端切向零或非有限，`:879-888`）→ 零弦长闭环 = `NonStraight`（`:890-895`）→ 端切向/每个细分段与弦
     共线检查（`:896-919`）→ `Straight`（`:920`）。不是"长度小于某值就当曲线"。
   - 与契约 3 类定义的对照：`docs/evidence/T15.0b_contract.md:294-298`；机器形式 `crates/aether-contracts/src/contract_v3.rs:35-44`。
2. **`Ok(false)` vs `Err` 与 D7.7 v3 完全一致。** 两后端都把"边类别"交给冻结判定表
   `contract_v3.rs:98-123` `evaluate_edge_parallel`：`Degenerate -> Err`、`NonStraight -> Ok(false)`、`Straight -> 角度/容差`
   （容差/角度越界 `Err`）；且 `NonStraight` 先于夹角，非法角度容差不会把曲线边变成 `Err`（契约
   `T15.0b_contract.md:300-301`）。接线点：解析 `selector.rs:194-205`（调用 `:203`）、OCCT `selector.rs:694-709`
   （`NonStraight|Degenerate` 角度置 0.0 `:705`，调用 `:707`）。
3. **`NormalParallel` 没有按 EdgeParallel 同规则处理（如实说明）。** 契约 v3 明确"`NormalParallel` 一半不变
   （曲面仍按 D7 #4 返 Err）"（`T15.0b_contract.md:288`、D7 #4 `:114`）。实现上 OCCT 仍对曲面 `Err`
   （`selector.rs:661-678`），解析后端仍只用存储法向给布尔、不区分曲面（`selector.rs:209-228`）；WP-K1 只把
   **退化法向/零 dir** 收紧为 `Err`（解析 `:214-227`，OCCT 原已如此 `:682-687`）。因此"面集合混有曲面"时两后端
   仍分叉，报告 `REPORT.md:36,77` 已列为 `not_covered`，本轮审查未发现隐藏的"已修"假象。

### 2.1 判据复跑表

| # | 判据/命令（HEAD 24d0121） | 实测 | REPORT 声称 | 结论 |
|---|---|---|---|---|
| 1 | `cargo test -j 1 -p aether-kernel --features occt --test wp_k1_selector`（`edge_parallel_matches_analytic_backend` 所在文件） | `4 passed; 0 failed; 0 ignored` | 4 passed | 通过 |
| 2 | `cargo test -j 1 -p aether-kernel --test wp_k1_selector`（默认 2 条，含 `degenerate_edge_still_errs`） | `2 passed; 0 failed` | 解析侧 1 passed（默认 2 条） | 通过 |
| 3 | `cargo test -j 1 -p aether-kernel-occt --features occt --test wp_k1_selector`（OCCT 侧 `degenerate_edge_still_errs` 等 2 条） | `2 passed; 0 failed` | OCCT 侧 1 passed（文件 2 条） | 通过 |
| 4 | `cargo test -j 1 -p aether-kernel` | 13 binaries / **57 passed** / 0 failed / 0 ignored | 57 | 通过 |
| 5 | `cargo test -j 1 -p aether-kernel-occt --features occt` | 11 binaries / **66 passed** / 0 failed | 66 | 通过 |
| 6 | `cargo test -j 1 -p aether-kernel --features occt` | 13 binaries / **75 passed** / 0 failed | 75 | 通过 |
| 7 | 既有测试名不丢（对 `docs/evidence/waves/W1/list_default.now` / `list_occt.now`，用作者脚本 + 本次复跑日志） | kernel `54/57 missing=0 added=3`；occt `63/66 missing=0 added=3`；kernel-occt 对 54 基线 `missing=0`（75 名） | 54/57、63/66、69/75、missing=0 | 通过（69 基线见 ⑤） |
| 8 | 相邻 crate 回归（非必过项） | `aether-lang` 11 / `--features occt` 11；`aether-app` 51 / `--features occt` 62，全 0 failed | 11/11/51/62 | 与 REPORT 一致 |
| 9 | `cargo fmt --all -- --check` | exit 0 | exit 0 | 通过（clippy 未复跑，见 ⑤） |

### 2.2 "明确不宣称整体修好"核对

- `REPORT.md:36` 明确 `fixed=2 / resolved=3 / not_covered=2` 并写"本 WP 不宣称 A10/R05 已整体修好"；
  两处半覆盖在代码上也确实各自只做了一半（A10 只对齐后端分叉、`top_k=4` 语义仍在；R05 只修 EdgeParallel、曲面 NormalParallel 未动）。
- **A10 的 top_k 半确在写范围外**：默认值在 `crates/aether-lang/src/parser.rs:712-724`（Faces/Edges 一律 `top_k: 4`），
  属 WP-K2 的写范围（V3 §4.3 WP-K2 row）。
- **R05 的 NormalParallel 曲面半确未偷懒**：要改的解析侧文件虽在 WP-K1 写范围，但会打断既有默认套件测试
  `crates/aether-kernel/tests/analytic_shell.rs:202-220`——该测试经 `caps_selector`（`:108-117`，用 `NormalParallel`）
  在含曲面的空心管上求选择器，任一曲面面返 `Err` 会让整次查询中止，而该测试不在本 WP 的授权变更清单内。
  报告给出的理由基本成立，但"需契约 v4"的说法不准确（见 ④-3）。

## ③ 破坏性验证记录

做法：对 HEAD 源码做**单点回退**（不做 git stash，避免动到其它文件）→ 跑指定测试 → `git checkout -- <file>` 恢复 →
复跑确认绿。所有回退均已恢复，审查结束时工作区干净；**未提交**。

| # | 回退的 hunk（HEAD 行号） | 预期 | 实测（交付版测试） | 恢复后 |
|---|---|---|---|---|
| 1 | OCCT `selector.rs:694-708`：在 `classify_edge_straightness` 之后把 `NonStraight` 直接 `return Err(...)`（恢复 v2 行为） | `occt_backend::edge_parallel_matches_analytic_backend` 红 | **exit 101**，panic `crates/aether-kernel/tests/wp_k1_selector.rs:376`："must decide curved edges as Ok(false), not Err" | 4 passed |
| 2a | 解析 `selector.rs:157`：只删 `edge.length_mm <= MIN_EDGE_LENGTH_MM \|\|`（保留零切向检查） | 按任务字面应红 | **仍绿（1 passed）**：夹具零长度边的切向也为零，被冗余的零切向条件兜住（见 ④-4） | 2 passed |
| 2b | 解析 `selector.rs:156-159`：删掉整个 `Degenerate` 分支 | `degenerate_edge_still_errs` 红 | **exit 101**，panic `tests/wp_k1_selector.rs:128`（零长度边被算成 `Ok(false)`） | 2 passed |
| 2c | OCCT `selector.rs:881`：只删 `curve_length <= MIN_EDGE_LENGTH_MM \|\|`（保留零切向检查） | — | **仍绿（1 passed）**：球极点/锥顶同样被零切向条件兜住 | 2 passed |
| 2d | OCCT `selector.rs:881-888`：删掉整个 `Degenerate` 分支 | OCCT 侧 `degenerate_edge_still_errs` 红 | **exit 101**，panic `crates/aether-kernel-occt/tests/wp_k1_selector.rs:72`（"zero length" 断言失败） | 2 passed |
| 3 | OCCT `selector.rs:988-997`：`apply_extreme` 恢复"仅分数 + dense id"排序（去掉面积/长度并列） | `occt_backend::axis_extreme_top_k_matches_analytic_backend` 红 | **exit 101**，panic `tests/wp_k1_selector.rs:425`："area 4000 vs 5000" | 4 passed |
| 4 | 解析 `selector.rs:214-227`：`NormalParallel` 恢复 `try_normalize(...).unwrap_or(+Z)` 静默回退 | `normal_parallel_degenerate_normal_errs` 红 | **exit 101**，panic `tests/wp_k1_selector.rs:186` | 2 passed |

结论：4 条 claimed 测试（kernel 的 4 条 wp_k1_selector + OCCT 的 2 条）对"去掉修复"敏感，不是空断言；
其中 #2a/#2c 说明"零长度"子句与"零切向"子句互为兜底，测试钉的是**退化类整体**（见 ④-4）。

## ④ 问题清单（非阻塞；按严重度）

1. **[中｜证据时效] proven-red 原始日志与交付版测试不一致。**
   `docs/evidence/waves/WP-K1/raw/proven_red_kernel_selector.log` 的 panic 行号（214/265/368/417）对不上 HEAD 的
   `crates/aether-kernel/tests/wp_k1_selector.rs`（128/186/376/425）——该文件在 red 采集后至少重排过约 80 行；
   `proven_red.json:7` 却写"red_state = 只有 WP-K1 测试存在"。影响：仓库里的 red 证据证明的是**旧版**测试。
   本次用 hunk 回退在交付版上重建了红（③），故不改变判据结论；建议 Lead 要求重捕一次 red 日志或让作者在 REPORT 注明版本差。
   （OCCT 侧日志基本对得上：`proven_red_occt_selector.log` 的 :42 与 HEAD 一致。）
2. **[中｜授权引用] case_change_record 的"授权依据"引用了不存在的话。**
   `docs/evidence/gate_s/case_change_records/WP-K1.json:9` 写"docs/NEXT_ROUND_PLAN_V3.md §4.3 WP-K1 动作（……允许翻转期望值，
   必须写 case_change_record + REPORT §4 理由）"，但该 plan 的 WP-K1 行（V3 §4.3 `:127`）没有这段文字。实际可引用的依据是
   §5.2.1（`:183`，"要改期望值必须在 REPORT §4 写理由 + 证据"）。翻转本身**只改期望值、未删断言、未放宽容差**
   （旧断言 Err+文案，新断言具体 `Ok(1 seam)` + `+X` 空选择，更强），记录的原/新断言与契约依据（D7.7 v3）是正确的。
3. **[低｜依据措辞] REPORT §5.2 说对齐 NormalParallel 曲面半"需契约 v4"。**
   契约 v3 明确该半不变、曲面仍应 `Err`（`T15.0b_contract.md:288` + D7 #4 `:114`），所以把解析侧改成 `Err` 是**实现既有契约**，
   不需要 v4；真正缺的是对既有测试 `analytic_shell.rs:202`（其 `caps_selector:108-117` 走 NormalParallel）的授权变更。
   这不影响"未覆盖"的事实，但会误导 Lead 的决策口径。
4. **[低｜测试强度] "零长度"子句未被单独钉住（两后端都是冗余兜底）。**
   解析 `selector.rs:156-159` 与 OCCT `selector.rs:879-888` 都把"零长度"和"零切向"合成一个 `Degenerate` 条件；夹具同时满足两者，
   因此只删零长度项测试仍绿（③ #2a/#2c）。契约把两者都归为 `Degenerate`（`T15.0b_contract.md:298`），行为正确；
   只是"零长度边仍 Err"这一行没有被独立证明。若 Lead 要求严格逐子句，需补一个"length=0 而非零切向"的构造夹具（现实中构造侧不会产生，优先级低）。
5. **[低｜越界（仅注释）] `crates/aether-kernel/tests/auto_kernel.rs:332-338` 有 1 处既有测试文件注释改动，不在本 WP 明示的允许清单内（两个 `selector.rs`/新测试/证据/case record）。**
   纯注释、无断言/行为变化（REPORT §4 已主动申报）。是否允许由 Lead 决定（删除该注释也不影响本 WP 功能）。
6. **[低｜断言口径] AxisExtreme 跨后端"同一组面/边"实际只比较了面积/长度多重集。**
   `crates/aether-kernel/tests/wp_k1_selector.rs:397-430` 的面比较用排序后面积，`:474-511` 的边只查 OCCT 侧长度；
   对"同分数+同面积"的对称面/边，集合差异不会被发现（REPORT §4 行为变化 3，`REPORT.md:69` 已自认对称等价物可能互换）。对 A10 的症状
   （抽壳打开面数）无实质影响；若 Lead 要求严格同集合，需补几何身份（面中心/边中点）断言。
   另：OCCT 新的 `apply_extreme` 比较器（`selector.rs:988-997`）沿用解析侧 `|Δscore|>1e-3` 的容差比较，不是严格全序；
   分数差成链落在 1e-3 内时排序序可能不确定（解析侧 `selector.rs:66-101` 原本即如此，属对齐代价，风险低）。

**记录项（不判不可信）**

- **契约文档"实现现状"已过时**：`crates/aether-contracts/src/contract_v3.rs:17-20` 仍写 "`EdgeParallel` in `aether-kernel-occt`
  still returns `Err`"；`docs/evidence/T15.0b_contract.md:312` 同。REPORT §5.3 已如实上报且按红线未改，建议 WP0.1 负责人/Lead 打勘误。
- **Gate-S 未复测/未新增用例**：`tools/gate_s/**` 未动（仓库也只有 3 个矩阵 case，无 per-WP case 文件）。R05/A10 相关的旧期望
  可能因本次行为变化而失真（REPORT §5.4 已上报）。按 V3 §3"四件套"字面，第 4 项缺失；但 §5.2 红线与 WP 行 scope 又互相冲突，
  属 plan 内部矛盾，需 Lead 决策（建议 WP-X1 前统一重基线）。
- **合并面**：`git diff --name-only 29ec799..master` 与分支改动 `comm -12` 为空 → 与 master `dca095a` 零文件重叠，可干净合并；
  契约（`crates/aether-contracts/**`、`T15.0b_contract.md`）diff 为 0 行。
- **未发现**：新增 `#[ignore]`/`should_panic`、删除既有断言（除授权翻转的那 2 行旧 Assert，被更强的新断言替换）、
  新增静默降级（反而删掉了 `unwrap_or(+Z)`）；只新增/收紧断言。

## ⑤ 未验证处（不猜）

1. **未在 red commit `29ec799` 的干净副本上重跑交付版测试**（需另起 worktree + 全量 OCCT 重建，成本高）；取而代之的是本次
   对 4 个 hunk 的破坏性回退（③），它证明的是"去掉修复则交付版测试红"，不等价于"red 日志就是交付版测试跑出来的"——
   而 ④-1 的行号差说明后者不成立。
2. **proven-red 的 69/75 基线不可复现**：仓内 W1 只有 `list_default.now`（kernel 54）与 `list_occt.now`（occt 63）两份台账，
   没有 69 名的 kernel-(occt feature) 基线文件；本次用 54 基线验证了 `missing=0`，75 总数与作者一致，但 69 这个数无独立来源。
3. **clippy 两条命令未复跑**（REPORT 判据 7 自评项，非本次三件事）：`fmt --check` 已复跑 exit 0；clippy 结论仅来自作者日志。
4. **Gate-S 未运行**（不在本审查三件事内，且需 Lead 统一基线）；R05/A10 相关 Gate-S 用例现状未核实。
5. **"解析侧 NormalParallel 改 Err 会让 analytic_shell_of_hollow_tube_has_constant_wall 失败"仅代码推理**（该测试的
   `caps_selector` 用 NormalParallel、空心管含曲面面 → 全查询会中止），未实际改代码验证。
6. **未跑 `cargo test --workspace`**；仅按任务要求跑了 `aether-kernel` 三种 feature 组合、`aether-kernel-occt`、
   并补跑 `aether-lang`/`aether-app` 的默认与 occt 组合。`aether-mcp`/`aether-server` 等未涉及。
7. **NormalParallel 曲面分叉未做运行时对照**（仅读代码 + 契约）；报告已将其列为 not_covered，未发现反例。
