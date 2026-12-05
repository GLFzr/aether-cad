# WP-S10 独立审查报告（反编译 lossy 诚实 A09 + MCP 接线 + 确定性）

- 审查对象：分支 `task/WP-S10`（worktree `G:/newcad/.worktrees/WP-S10`，HEAD `6f5df661d9fbbf4c9f1bb60350598c65b786ee98`，声明基线 `0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`；修复 commit 轮 1 `76e5ea7`、轮 2 `7ddc171`）。
- 审查方式：无项目历史记忆的独立审查；只读代码 + 复跑判据 + 破坏性回滚（全部还原），不改代码/测试、不提交。
  环境按任务书：`cargo 1.99.0`、`-j 1`、`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S10`、`TMP/TEMP=G:\newcad\target\tmp`、`OCCT_ROOT=...occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；审查日志在仓外 `G:/newcad/target/wt/WP-S10/rev_*.log`。
- 审查中额外发现：本地 `master` 已前进到 `5a64300`（比声明基线多 20 个 commit，含 WP0.1 契约 v3、WP0.2 Gate-S 仪器、WP-S3/S5 内核修复）。`git merge-tree --write-tree master HEAD` exit 0（无文本冲突）。本报告 §④-P1/P2 即这两个面带来的合并风险/记账问题。

---

## ① 判定

**有条件可信（代码判据 0 阻塞项；2 条合并前条件 + 2 条合并时补录/订正）。**

四条声称判据全部独立复跑绿，且每一条都能被破坏性回滚打红（§③）；根因命中 V3 §4.2 WP-S10 的动作（诚实标注 + 重名 Err），不是"压症状"：

- **lossy 是真实误差，不是声明值/请求值**：`LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT = 0.1`（`crates/aether-decompiler/src/honesty.rs:39`）；`assess_reconstruction` 用 `reconstructed_volume - source_volume` 与相对百分比计算 `lossy`（`honesty.rs:99-120`），source 取输入快照的 `volume_after_mm3`（`honesty.rs:172`）；MCP 产品臂用**私有 `WorkspaceKernel` + `IncrementalDagEvaluator` 实际重算**发出的 DSL（`crates/aether-mcp/src/tools.rs:1717-1727`），再把 `lossy/degraded/degraded_reason/volume_error_mm3/volume_error_percent/absolute.../source/reconstructed/threshold` 带出（`tools.rs:1757-1785`）。无法重算 → `Err(Unverifiable)`（`honesty.rs:181-192`），MCP 映射 `tool_unsupported`（`tools.rs:1745-1755`）。
- **重名参数 → Err**：生成阶段用结构化 `parameter_names` 向量检测重名（不是 DSL 字符串匹配），返回 `DecompileError::DuplicateParameter{name, occurrences}`（`crates/aether-decompiler/src/codegen.rs:28-43`）；`decompile_snapshot` 在重算前传播（`honesty.rs:159-174`）。`CircularHolePattern` 的 `hole_diam_{pat_idx}` 与 `ThroughHole/BlindHole` 的 `hole_diam_{bore_idx}` 是两个独立计数器，冲突根因与 A09 一致（`codegen.rs:163-167`/`194`）。注意：检测位置在 **codegen 发射阶段**而非 recognizer，但基于生成参数名向量、先于任何字符串输出/重算，判据要求的"重名 → Err"成立（字面"识别阶段"不成立，见 §④-P5）。
- **MCP 不是"又包一层成功"**：重名件 → `supported:false / status:"unsupported"`，reason 点名 `hole_diam_1`，无 `dsl`/无 `lossy`（`tools.rs:1730-1744`，`mcp_decompile_duplicate_params_is_refused` 用 `result.get("dsl").is_none()` 钉住）；lossy 件 → 真实成功但显式 `lossy:true/degraded:true` + 实测误差 + `threshold`（`tools.rs:1768-1785`），符合 WP 动作"标 lossy 而非拒绝"。
- **确定性是真排序**：`sorted_face_ids()` 驱动 fillet/base/pocket 三处遍历（`crates/aether-decompiler/src/recognizer.rs:61-71,81,115,301`），`inner_cyls` 排序（`:151`），counterbore 共享台阶候选排序（`:186-187`）；`aag::from_exact_step_solid` 按排序后的 face/edge id 遍历（`crates/aether-decompiler/src/aag.rs:68-72,123-126`），`active_arcs` 按 `(edge_id, neighbor_face_id)` 排序（`aag.rs:145-159`）。不是"HashMap 碰巧稳定"——回滚这些 hunk 后测试 5/5 独立进程红（§③-C）。
- **旧 API 兼容**：`generate_aether_dsl` 逐字节不变（§②-6 的独立探针：把基线 `0f8e5cc` 与 HEAD 的 `codegen.rs` 原文分别 `include!` 编译，同一组特征输入输出逐字节相同）。
- **无放宽/删测试/越界**：`git diff --diff-filter=DM 0f8e5cc...HEAD` 为空；只新增 3 个测试文件；既有源文件 `#[test]` 计数逐文件相同（decompiler `codegen` 1；mcp `catalog` 3/`honesty` 4/`section` 3/`server` 7/`surfaces` 6/`tools` 5 = 28）；`crates/aether-mcp/src/tools.rs` 只有 import hunk（`tools.rs:9`）与 `aether_decompile_step_to_dsl` 一个 arm（`tools.rs:1703-1796`）两处；`Cargo.lock` 仅 +1 行（test-only）；契约/内核/求值器/其它工具零改动。

合并前条件（不阻断"判据成立"，但阻断"合并即绿"）：

- **C1（合并前必须做）**：在现 master（`5a64300`）上重跑 `cargo test -j 1 -p aether-decompiler -p aether-mcp` 核对 pinned 数值是否仍成立。理由：master 已合入 WP-S3，其修复的布尔后凸性/二面角标签（`crates/aether-kernel/src/exact_tessellator.rs:1598-1615`）正是 decompiler 输入快照 `EdgeMetadataContract.convexity/dihedral_angle_deg` 的来源（`tessellator.rs:227` exact boolean → `:364 to_edge_metadata`），而本 WP 的期望值（+48.9592%、`hole_diam_1`×2、718,036.466879）是在旧内核 `0f8e5cc` 上采集的。**静态分析：bracket 是 box−pocket/holes 的 exact boolean，边标签会变，识别结果与重名是否保持不保证；本审查未做合并构建（同机已有 8 个 cargo/2 个 rustc/1.8GB link 并发构建，按 HANDOVER §5.3 不叠加），故此项未验证**。若变，按 D-011 的 baseline 变更台账重采，不许原样沿用或静默改绿。
- **C2（合并时记账）**：合并后冻结用例 `C-AUDIT-A09-decompile` 的裁决会变，但结果取决于 C1 的未验证项：若 bracket 仍触发重名（本分支的直接证据）→ 工具返回 `unsupported`/无 `dsl` → 经 master driver 的 `fatal` 短路变 **UNKNOWN**（离线复现见 §④-P2），lie 59→58、unknown 7→8，A09 不计 resolved；若 WP-S3 内核修复后 bracket 不再重名 → 工具返回 lossy 成功、体积仍不等于源体积，该冻结用例仍是 **LIE**（不改善）。两种情形下 A09 都不会由该用例记 resolved；D-009 已把 WP-S10 的 Gate-S 用例补录交给 W1 收尾任务，补录用例必须按"诚实 lossy"口径断言（如 `degraded:true`/`lossy` 字段），不能沿用该冻结用例的精确体积口径。
- 合并时补录：C3 = 在 `docs/evidence/waves/LEAD_DECISIONS.md` 补 WP-S10 扩范围条目（REPORT 声称 Lead 2026-12-06 裁决写 `crates/aether-mcp/src/tools.rs`，但 master 该文件目前无 WP-S10 条目；本审查的 Lead 指令把该文件仅 decompile arm 列入允许范围，故不判越界）；C4 = 订正 `proven_red.json` 内部数字（见 §④-P6）。

---

## ② 逐条判据复跑结果

环境：`cd /g/newcad/.worktrees/WP-S10`；`PATH`/`TMP`/`TEMP`/`CARGO_TARGET_DIR`/`OCCT_ROOT` 按任务书；HEAD `6f5df66`；默认特性。

| # | 判据（V3 §4.2 WP-S10 行 / Lead 追加） | 命令 | 实测输出 | 结论 |
|---|---|---|---|---|
| 1 | `decompile_reports_lossy_with_error` | `cargo test -j 1 -p aether-decompiler --test wp_s10_decompile_honesty -- --nocapture` | exit 0；4 passed / 0 failed。shaft：source 123,344.080 → reconstructed 183,732.390 mm³，误差 +60,388.310 mm³（+48.9592%），`lossy=true`，threshold 0.1%；桩测试断言"重建闭包恰好被调用 1 次" | ✅ 通过 |
| 2 | `duplicate_param_name_is_error` | 同上 | exit 0；合成 pattern+through-hole → `Err(DuplicateParameter{name:"hole_diam_1", occurrences:2})`；真实 bracket 快照同样 `Err`；被拒绝时重建调用 0 次（测试 `Cell` 计数） | ✅ 通过 |
| 3 | `mcp_decompile_reports_lossy` | `cargo test -j 1 -p aether-mcp --test wp_s10_mcp_decompile -- --nocapture` | exit 0；2 passed / 0 failed。返回体 `lossy=true, degraded=true, status="ok", supported=true`；`volume_error_mm3=60388.3102750964`、`volume_error_percent=48.95922892482652`、`lossy_threshold_percent=0.1`、source `123344.07955611074`、reconstructed `183732.38983120714`；bracket → `supported=false/status:"unsupported"`、reason 含 `hole_diam_1`、无 `dsl`/`lossy` | ✅ 通过 |
| 4 | `decompiler_output_is_byte_identical_across_runs` | `cargo test -j 1 -p aether-decompiler --test wp_s10_determinism` | exit 0；1 passed / 0 failed。同一输入 3 次 DSL 逐字节相同；`param hole_diam_1 =` 恰 2 次；钉住重建体积 718,036.466879 mm³（+31.7142%，与 DEEP_TEST N8 的 718,036.47 一致） | ✅ 通过 |
| 5 | 全量 crate 套件 | `cargo test -j 1 -p aether-decompiler`；`cargo test -j 1 -p aether-mcp` | decompiler **6 passed / 0 failed**（既有 1 + 新增 5）；mcp **30 passed / 0 failed**（既有 28 + 新增 2）。与 REPORT §2 的 6/30 一致 | ✅ 通过 |
| 6 | 旧 API `generate_aether_dsl` 逐字节不变（兼容性） | 独立探针（仓外 `G:/newcad/target/tmp/rev_oldapi/`）：基线 `0f8e5cc` 与 HEAD 的 `codegen.rs` 原文各自 `include!`，同一镜像 `RecognizedFeature` 输入调两者 | 9/9 `IDENTICAL`（empty / all_variants / legacy_duplicate_case × part_name=part/bracket/shaft，356~1597 B 逐字节相同）；旧 API 对重名输入仍输出 2 次 `hole_diam_1`（兼容性保留），新 checked API 拒绝 | ✅ 通过 |
| 7 | Cargo.lock 仅 +1 行、test-only | `git diff --numstat 0f8e5cc...HEAD -- Cargo.lock`；读 `crates/aether-decompiler/Cargo.toml` | `1 0 Cargo.lock`（唯一改动是 `aether-decompiler` 的依赖表加 `aether-lang`）；该边来自 `[dev-dependencies]`，库代码不 link 求值器；`aether-lang`/`aether-kernel` 反向不依赖 decompiler（无环） | ✅ 通过 |
| 8 | fmt 保持绿 | `cargo fmt --all -- --check` | exit 0（REPORT §2-7 的声明属实） | ✅ 通过 |
| 9 | 交叉冒烟（声明"不破坏正常路径"） | `cargo test -j 1 -p aether-app`（master 的 decompiler 调用方：`golden_cad_benchmarks.rs`） | exit 0；13 个测试目标 **48 passed / 0 failed**（含 `gold_08_step_dumb_solid_aag_decompile_and_recompile`） | ✅ 通过 |
| 10 | `--features occt` 编译（新 arm 在 occt 构建下的编译面） | `cargo check -j 1 -p aether-mcp --features occt` | exit 0（2m39s；`aether-mcp`/`aether-decompiler`/`aether-lang` 均 Checking 通过）；运行时语义未测 | ✅ 编译通过（运行未验证） |
| 11 | clippy | 未重跑（读 `after_fix_clippy.txt`：`Finished dev profile`，无 warning/error） | — | ⚠️ 未独立复跑（非四条判据） |

**产品数值独立复算**（判据 3 的诚实性重点）：

```
reconstructed - source = 183732.38983120714 - 123344.07955611074 = 60388.3102750964   （与 payload 逐位相等）
(rec - src) / src * 100  = 48.95922892482652 %                                        （与 payload 逐位相等）
threshold 0.1% 与源码常量 LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT = 0.1 一致
box 退化样例：source 160000.000 = reconstructed 160000.000（100×80×20），lossy=false，0.000000%
```

---

## ③ 破坏性验证记录（回滚 → 红 → 还原 → 绿）

**A. lossy 阈值改回恒 false** — 改 `crates/aether-decompiler/src/honesty.rs:109-110` 为 `let lossy = false;`

```text
cargo test -j 1 -p aether-decompiler --test wp_s10_decompile_honesty   → exit 101
  decompile_reports_lossy_with_error  FAILED  panicked at tests/wp_s10_decompile_honesty.rs:101
  test result: FAILED. 3 passed; 1 failed
cargo test -j 1 -p aether-mcp --test wp_s10_mcp_decompile              → exit 101
  mcp_decompile_reports_lossy  FAILED  panicked at tests/wp_s10_mcp_decompile.rs:53
  test result: FAILED. 1 passed; 1 failed
```

`git checkout -- honesty.rs` 还原后两套件复绿（6 passed / 30 passed）。→ 判据 1、3 都有负载，不是空断言。

**B. 去掉重名校验** — 删掉 `crates/aether-decompiler/src/codegen.rs:30-38` 的检测循环

```text
cargo test ... --test wp_s10_decompile_honesty   → exit 101
  duplicate_param_name_is_error  FAILED  panicked at tests/wp_s10_decompile_honesty.rs:180（expect_err 失败）
  test result: FAILED. 3 passed; 1 failed
cargo test -p aether-mcp --test wp_s10_mcp_decompile  → exit 101
  mcp_decompile_duplicate_params_is_refused  FAILED  panicked at tests/wp_s10_mcp_decompile.rs:105
```

还原后复绿。→ 判据 2 有负载，MCP 拒绝语义也被同一测试钉住。

**C. 去掉确定性排序** — `git checkout 0f8e5cc -- crates/aether-decompiler/src/{aag,recognizer}.rs`（回滚全部排序 hunk，测试保留 HEAD 版）

```text
cargo test ... --test wp_s10_determinism     → exit 101
  decompiler_output_is_byte_identical_across_runs FAILED  tests/wp_s10_determinism.rs:58
  （单独进程 5/5 次 FAILED；left/right 差异显示 hole_diam_1 的赢家与 drill_hole 顺序随迭代序漂移，
    与 proven_red_determinism_output.txt 同型）
```

还原后复绿；另跑**5 个独立进程**该测试均通过，打印的 rebuild volume 恒为 718,036.466879（与 pinned 一致）。→ 判据 4 有负载，排序是真实修复而非偶然稳定。

**还原核对**：三次破坏后 `git status --porcelain` 均为空（写本文件前）；全量复跑 decompiler 6/6、mcp 30/30 绿。审查未提交、未改任何测试/产品代码。

---

## ④ 问题清单（按严重度；文件:行号）

**P1【中｜合并前必须处理｜阻塞"合并即绿"】** master 已前进 20 个 commit，pinned 数值可能失效（详见 §①-C1）。
证据：master `5a64300` 的 `crates/aether-kernel/src/exact_tessellator.rs:1598-1615` 修正布尔后凸性/二面角（旧内核 5~6/12 箱棱错，修复后 14 Convex/0 Concave/1 SmoothTangent，见 master `docs/evidence/waves/WP-S3/REPORT.md` §1）；该 metadata 经 `crates/aether-kernel/src/tessellator.rs:227`（exact boolean）→ `:364 to_edge_metadata` 进入 decompiler 输入快照。本 WP 钉住的 `tests/wp_s10_decompile_honesty.rs:54-66,118-126`（+48.9592%、183,732.39）与 `tests/wp_s10_determinism.rs:20,68-73`（718,036.466879、`hole_diam_1`×2）均在旧内核上采集。`merge-tree` 无文本冲突 ≠ 行为不变；合并前须重跑两套件（见 §⑤-1）。

**P2【中｜合并时记账】** 冻结 Gate-S 用例 `C-AUDIT-A09-decompile` 的裁决在合并后不再有"LIE→resolved"的改善路径（前提：bracket 重名行为在合并树上仍成立，见 §④-P1）。
证据：master `docs/evidence/gate_s/report_baseline.json` 里该 case `verdict=lie`（observed 718036.4668787064 vs expect 545147.3502999657）；若本分支的 bracket 仍触发重名（本分支测试直接证据），工具返回 `supported:false` 且无 `dsl` → master `tools/gate_s/driver.py` 的 `source_from_mcp` 分支写 `fatal=true`（"no aether_decompile_step_to_dsl.dsl …"）→ master `tools/gate_s/model.py judge()` 在 `obs.fatal` 处**先于** `explicit_refusal()` 直接返回 `unknown`。我用 master 的 `model.py` 离线复现（构造 post-merge obs）：`fatal` 存在 → **unknown**；把同一拒绝去掉 fatal → **refused**。后果：lie 59→58（改善），unknown 7→8（fail-closed），A09 不计 resolved；若重名消失，则该用例仍 LIE（lossy 成功但体积不等于源体积），不改善。D-009 已把 WP-S10 的 Gate-S 用例补录交给 W1 收尾任务 → 补录须按"诚实 lossy"断言（`degraded:true`/`lossy`/误差字段；instrument 的 `check_degraded` 会递归从 `obs["mcp"]` 读到该字段），不能沿用精确体积口径。

**P3【低｜新诚实面的边界缺陷】** 源体积 0/NaN → `lossy=false`（假 exact）。`crates/aether-decompiler/src/honesty.rs:101-110`：`|source| <= f64::EPSILON`（含 NaN 比较为 false 的情况）时 `volume_error_percent` 被强制 `0.0`，随后 `lossy` 只看有限性 → false；与 `:107-108` 注释"non-finite must never be reported as exact"的意图相悖。退化/空快照会得到 `lossy:false` + 巨大 mm³ 误差。建议：source 非有限或 `|source|<=EPS` 且误差非零/非有限 → `lossy=true`（或 `Unverifiable`），并补边界测试。

**P4【低｜文档过度声明】** `crates/aether-decompiler/src/honesty.rs:20-23`："a caller cannot obtain a `lossy: false` verdict without actually re-evaluating the DSL" —— 库层 `assess_reconstruction(reconstructed_volume_mm3: f64)` 接受任意数，调用方直接传 source volume 即可得 `lossy:false`。产品 MCP 路径确实重算（`tools.rs:1719-1727`），所以"产品诚实"成立；但该句在库层为假，`proven_red.json` 的 fix 段也重复了该说法。建议改措辞或把"测量令牌"做进类型。

**P5【低｜口径】** "重名参数在**识别阶段**返 Err"字面不成立：检测在 codegen 生成阶段（`codegen.rs:28-43`），基于生成参数名向量（结构化、非 DSL 字符串匹配），且 `decompile_snapshot` 在任何重算前传播；旧 API `generate_aether_dsl`（`codegen.rs:18-20`）仍静默输出重名 DSL（兼容性保留，产品无调用者，仅 `aether-app` golden 测试调用旧 API）。

**P6【低｜证据卫生】** `docs/evidence/waves/WP-S10/proven_red.json:125` `after_fix_tests: 5`（实际 decompiler 6）；`:147` `scope` 仍写 "No contract file, kernel, evaluator, MCP tool or existing test was modified"（与轮 2 改 MCP 矛盾；`:148` 起的 `scope_note` 已说明轮 2，属旧字段未更新）；`proven_red_source.rs:10` 引用不存在的 `proven_red_output.txt`（实际文件为 `proven_red_behavior_output.txt`）；`after_fix_crate_tests*.txt` 是轮 1 的 5 测试日志（轮 2 的 6 测试日志在 `after_fix_decompiler_tests.txt`，命名易误读）。

**P7【低｜测试覆盖】** 确定性测试只覆盖 bracket 一个模型（同进程 3 次；对 per-HashMap `RandomState` 足够，但无跨进程字节比对；测试不打印 DSL，故无法从外部直接比字节。我做了 5 次独立进程运行，pinned 体积一致）。fillet/pocket/counterbore 识别路径没有"重复运行"回归。

**P8【低｜MCP 覆盖】** 只有 lossy(success) 与 duplicate(refused) 两条；无 `lossy:false` 精确件、无 `Unverifiable→unsupported` 的 MCP 级测试；`--features occt` 只做了编译检查。

**P9【信息】** `docs/evidence/waves/WP-S10/REPORT.md:3` 报数 `fixed=3 / resolved=3 / not_covered=1` 口径未定义（A09 是单条 register 条目），无法复核；建议按 V3 §1 的统计对象说明。

**P10【信息｜范围留痕】** `crates/aether-mcp/src/tools.rs` 超出 V3 §4.2 表里 WP-S10 的 `crates/aether-decompiler/**`；REPORT 声称 Lead 2026-12-06 裁决扩写，但 master 的 `docs/evidence/waves/LEAD_DECISIONS.md` 目前无 WP-S10 条目（该文件头要求扩范围必须留痕）。本次审查的 Lead 指令已把该文件（仅 decompile arm + import）列入允许范围，故**不判越界**；合并时应补 D-0xx。

**P11【信息｜与 D17 的关系】** master 契约 v3 的 D17（表示诚实五字段）针对**几何结果**；本工具返回 DSL + 体积对账，不是几何结果，不强制五字段；现有 `degraded/degraded_reason` 命名与 D17 一致，缺 `representation/accuracy/schema`。若后续把该工具纳入 D17 口径，需补字段或明确豁免；当前不判违约。

**P12【信息｜status 口径】** MCP lossy 结果 `status:"ok"` + `degraded:true`（`tools.rs:1765-1785`），与仓库既有"降级 → `status:"degraded"`"约定（`crates/aether-mcp/src/honesty.rs:47,65`；测试 `honesty.rs:145-156` 断言 mock 的 status=degraded）不一致。Gate-S 的 REFUSED 只认 `status:"unsupported"`（`model.py explicit_refusal`），故本结果不会被误判 refused；但若 Lead 裁定 degraded 结果 status 应为 "degraded"，需同步改 `tools.rs` 与 `tests/wp_s10_mcp_decompile.rs:50`。当前不影响四条判据，属口径待裁。

---

## ⑤ 无法验证 / 未验证的地方

1. **合并构建后的行为（最重要）**：master（`5a64300`）+ 本分支的合并树未构建/未跑（同机审查时已有 8 个 `cargo.exe`/2 个 `rustc.exe`/1.8GB `link.exe` 并发构建；HANDOVER §5.3 要求不叠加构建，且合并属 Lead 动作）。`git merge-tree` 只证明无文本冲突，**不证明 pinned 数值/重名行为在 WP-S3 内核修复后仍成立**（§④-P1）。
2. **全量门**：`cargo test -j 1 --workspace`（master 基线 260）、occt 套件（194）、workspace clippy 均未由我跑；已用交叉冒烟替代：`-p aether-app` 默认 48 passed/0 failed，`-p aether-mcp --features occt` check exit 0。
3. **occt 运行时语义**：`--features occt` 下 `AutoKernel` 的重算体积/ lossy 判定未运行（只编译）；Gate-S 两构建口径未验证。
4. **proven-red 未逐条在 `0f8e5cc` 重跑**：基线 worktree 已删除（`target/wt/WP-S10-baseline` 目录还在但源码树没了）。替代证据：①基线源码确实无 `honesty` 模块、无 MCP `lossy` 字段（`git show 0f8e5cc:...` 可核）；②我回滚确定性 hunk 后复现出与 `proven_red_determinism_output.txt` 同型的失败（含相同 left/right 漂移）；③`proven_red_source.rs` 的缺陷诊断断言是真实计算（误差由 evaluator 重算，不是硬编码），并在日志中给出 +48.9592%/重名 2 次。结论：proven-red 声明**可信但未逐条重跑**。
5. **Gate-S 最终数字**：§④-P2 的 LIE→UNKNOWN 是用 master 的 `model.py` 离线复现（未跑 `run.py`、未重建二进制）；最终以 Lead 的 gate 日志为准（注意 W1 台账的坑：Gate-S 只读 `target/debug/aether-app.exe`，必须先重建）。
6. **并行 WP**：未审查其他分支/已合并 WP 的代码质量（仅用 master 状态/证据做交叉核对）。
