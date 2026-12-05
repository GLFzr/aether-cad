# WP-S2 独立审查报告

> **审查代理**：rev-s2（无项目历史记忆） · **日期**：2026-12-06
> **对象**：分支 `task/WP-S2` @ `841453b`（worktree `G:/newcad/.worktrees/WP-S2`）；WP-S2 自身代码提交 `69a5eae`（父 `bd767e2`）
> **基线**：任务书写「master = `f5fe4b3`」。审查期间 master 被 Lead 推进（`78b17e3` WP-K3、`dca095a` WP-S10 follow-up），`merge-base(master, task/WP-S2)` 仍为 `f5fe4b3`；分支上还有一个**旧版 WP-S10 线**（`b625fdd`），master 现在已有其修复 follow-up。本报告对 WP-S2 的代码只看 `69a5eae` 的 delta；对测试按 branch HEAD 实跑。
> **一致性核对**：`git diff 69a5eae HEAD -- crates/aether-kernel/src/{healing,step_io,tessellator}.rs crates/aether-lang/src/evaluator.rs` 为空 → HEAD 上这 4 个文件即 `69a5eae` 的版本（后续 merge 未改它们）。
> **红线**：未修改产品代码/测试、未提交。破坏性验证用临时改回、`git checkout --` 还原，最终 `git status` 干净（下方 §③ 有记录）。

---

## ① 判定：有条件可信（0 个「WP-S2 代码」阻塞；1 个合并方式阻塞 + 2 个交付条件）

**6/6 声称判据复跑全绿；3/3 破坏性验证都变红；无删测试/`#[ignore]`/放宽断言；无越界改动。** REPORT 的核心数字（kernel 60 / lang 12 / kernel+occt 76）属实；WP-S2 的 4 个产品文件确实新增了真实的诚实通道（D17 五字段、STEP 文件头 `DEGRADED`、凹边/超限显式 `Err`、假特征 `Err`），根因方向成立。

但以下 3 条必须先处理（否则不能按现状合并/不算完整交付）：

### C1【阻塞合并】分支树在 `-p aether-mcp` 上是红的（非 WP-S2 代码导致，但合并会红）
- 实测：`cargo test -j 1 -p aether-mcp` → **29 passed / 1 failed**，失败的是 WP-S10 的
  `wp_s10_mcp_decompile.rs::mcp_decompile_reports_lossy`：反编译出的 DSL 含 `pocket(...)`，求值器回
  `Unsupported AetherScript pipeline operation 'pocket'`。
- 原因链：分支在 `f0c0ffa` 把**旧版 WP-S10**（`b625fdd`）合了进来；master 后来用
  `893dee6`/`7d31a51`/`dca095a`（标题即 "merged-tree pocket interaction"/"supported pocket DSL"）修掉了
  同一问题。WP-S2 REPORT 的「post-merge app+mcp 79 passed」是**第一次 merge（`5a64300`）**时跑的
  （`green_postmerge_app_mcp_suites.txt` 里没有 `wp_s10_*` 测试，只有 51 app + 28 mcp unit = 79，可证
  它早于 WP-S10 合并生成）；第二次 merge（`f0c0ffa`，含 WP-S10）之后**只复跑了 kernel+lang**
  （REPORT §2 末行、proven_red.json `final_results` 均如此），所以没发现这条红。
- 处理建议：**不要把分支树整体合并**。把 WP-S2 的 delta（`69a5eae`，4 个产品文件 + 3 个新测试）
  cherry-pick 到当前 master（`dca095a`），或先 `git merge master` 进分支解决 WP-S10 旧线后
  **全量复跑** kernel/lang/occt/app/mcp。

### C2【条件】D17 只做到「库层 + STEP 文件字节」，产品 JSON 出口仍看不到 degraded
- `ConstructiveStepSnapshot` 无 honesty 字段（`crates/aether-contracts/src/lib.rs:244-263`）；
  HTTP `/api/evaluate`、MCP 工具返回的 snapshot 里都没有 `degraded/degraded_reason/accuracy/schema`。
- 新通道 `HybridGeometryKernel::representation_honesty(handle)`（`crates/aether-kernel/src/tessellator.rs:57-58`）
  **除实现外无任何调用方**（产品/测试都没读）；`AutoKernel`（occt 构建下的 MCP 内核，
  `crates/aether-mcp/src/tools.rs:64-66`）完全没有该通道 → REPORT §5.1/§5.2 自认。
- 因此：S06/A07 的「面片化导出」在产品层**有一条可见通道**——STEP 文件 `FILE_DESCRIPTION` 里的
  `DEGRADED` 文本（`step_io.rs:611`，旧 trait `write_step` 也走这条路，见 `step_io.rs:564-575`）；
  但 **S05 的「OCCT 静默回退到解析折面」在 HTTP/MCP 结果里仍不可见**，只有导出成 STEP 后才可见。
  本 WP 的判据确实只覆盖了库层（+导出文件字节）。若 Lead 要求产品出口诚实，需 S12/契约 v4 补快照字段；
  否则应把 S05 记为「库层已诚实、产品层待接」，而不是在 REPORT §1 写 `fixed`。

### C3【条件】四件套缺 Gate-S 用例
- V3 §3 要求每个 WP 交 Gate-S 用例 + 报告；REPORT §5.3 自认「红线禁止改 `tools/gate_s/**`，请
  gate-build/Lead 登记」。这是流程缺件，不是代码问题；合并前需由 Lead/gate-build 落 `WP-S2-*` 用例，
  否则 Gate-S 对 S05/S06/S09/S10/S16 的覆盖不变。

**结论**：WP-S2 的代码改动本身**可信**（6/6 判据有真断言、可被破坏性验证打红、无作弊迹象）；
但**分支不可按现状合并**（C1），且交付/验收上还有 C2/C3 两个必须记录的缺口。

---

## ② 逐条判据复跑（branch HEAD `841453b`，命令均在本 worktree + 私有 target 下）

| # | 判据 | 命令 | 实跑结果 | 判定 |
|---|---|---|---|---|
| 1 | `fillet_fallback_reports_actual_radius` | `cargo test -j 1 -p aether-kernel --test wp_s2_representation_honesty` | 1 passed；输出 `requested=60.000 measured=48.013684 max_safe=49.000000 chord_bound=3.654824` | 通过 |
| 2 | `concave_fillet_noop_is_error` | `cargo test -j 1 -p aether-kernel --test wp_s2_honest_failures` | 1 passed（3 个中） | 通过 |
| 3 | `fake_feature_is_rejected` | `cargo test -j 1 -p aether-lang --test wp_s2_fake_features` | 1 passed | 通过 |
| 4 | `faceted_step_marks_degraded` | 同上 #1 | 1 passed；`schema=Some(Ap242)` 且 `validate_schema_against_step` 过；断言读的是导出**字节文本**里的 `FILE_DESCRIPTION ... DEGRADED`（`wp_s2_representation_honesty.rs:182-200`） | 通过 |
| 5 | `edge_truncation_is_error_or_complete` | 同上 #2 | 1 passed（走 `Err` 分支） | 通过（见 P5） |
| 6 | `faceted_export_file_declares_degraded` | 同上 #2 | 1 passed；旧 API `compile_brep_solid_to_stp_string` 产出的文件头含 `DEGRADED`（`wp_s2_honest_failures.rs:213-230`） | 通过 |
| — | 6 条合计 | — | **3 + 2 + 1 = 6 passed / 0 failed** | **6/6** |

套件级复跑（与 REPORT 数字核对）：

| 命令 | 实测 | REPORT 声称 | 核对 |
|---|---|---|---|
| `cargo test -j 1 -p aether-kernel` | **60 passed / 0 failed** | 60（final merge） | ✅ |
| `cargo test -j 1 -p aether-lang` | **12 passed / 0 failed** | 12 | ✅ |
| `cargo test -j 1 -p aether-kernel --features occt` | **76 passed / 0 failed** | 76（第一次 merge 后） | ✅ |
| `cargo test -j 1 -p aether-app` | **51 passed / 0 failed** | —（最终合并未声称） | ✅ |
| `cargo test -j 1 -p aether-mcp` | **29 passed / 1 failed**（失败为 WP-S10 的 `mcp_decompile_reports_lossy`） | 「final merge 只跑了 kernel+lang」 | ❌ 见 C1 |
| `cargo test -j 1 -p aether-kernel -p aether-lang`（还原后终跑） | **72 passed / 0 failed** | 72 | ✅ |
| `cargo fmt -p aether-kernel -p aether-lang -- --check` | exit 0 | 绿 | ✅ |
| `cargo clippy -j 1 -p aether-kernel -p aether-lang --all-targets -- -D warnings` | exit 0（5.23s，缓存） | 绿 | ✅ |

> REPORT「pre-merge 59/12/74」只在历史日志里，未在 pre-merge 树上复跑（未验证，见 §⑤）。
> OCCT 套件另做 3 次连续多线程重跑（默认 test-threads），3/3 无 segfault、无失败。

---

## ③ 破坏性验证（3 条，全部「改回 → 红 → 还原 → 绿」）

| # | 回退的 hunk | 改动 | 预期 | 实测（exit code / 失败断言） |
|---|---|---|---|---|
| A | 「报真实半径」逻辑 | `crates/aether-kernel/src/healing.rs:166-182` 的「从产出 B-Rep 读回实测半径」整块替换为 `let actual_radius_mm = requested_radius_mm;`（即退回「报请求值」） | `fillet_fallback_reports_actual_radius` 红 | **exit 101**；`wp_s2_representation_honesty.rs:81` panic：`reported radius 60.000000000 mm must be the MEASURED blend radius 48.013683594 mm, not the planned one` |
| B | FACETED 降级标记 | `crates/aether-kernel/src/step_io.rs:611` 把 `format!("AETHER-CAD Faceted B-Rep Export [{FACETED_EXPORT_DEGRADED_MARKER}]")` 改回 `format!("AETHER-CAD Faceted B-Rep Export")` | `faceted_export_file_declares_degraded` 与 `faceted_step_marks_degraded` 红 | **exit 101 / 101**；`wp_s2_honest_failures.rs:227` 与 `wp_s2_representation_honesty.rs:197` panic：`got: FILE_DESCRIPTION(('AETHER-CAD Faceted B-Rep Export'),'2;1')` |
| C | 12 边截断检查 | `crates/aether-kernel/src/healing.rs:21` 的 `MAX_BEVEL_EDGES_PER_CALL: usize = 12` 改为 `1000`（等于放回截断前的「不设门」） | `edge_truncation_is_error_or_complete` 红 | **exit 101**；`wp_s2_honest_failures.rs:164` 的 `Ok` 分支 panic：`apply_fillet returned Ok for 24 selected edges (limit 12) but produced only 25 blend face(s); ...` |

**还原后复跑**：`wp_s2_honest_failures` 3 passed、`wp_s2_representation_honesty` 2 passed、`wp_s2_fake_features` 1 passed，`-p aether-kernel -p aether-lang` 72/0；`git status --short` 为空；`grep -r "DESTRUCTIVE REVIEW MUTATION" crates/` 无残留。→ **判据会红，证明它们不是空断言。**

> 方法：临时用脚本改文件 → 跑单个用例 → `git checkout -- <file>` 还原（未 stash、未 commit）。改动只发生在 2 个产品文件，未碰测试。

---

## ④ 问题清单（按严重度；文件:行号）

### P1【高 · 合并阻塞】分支树 `aether-mcp` 1 红（旧 WP-S10 线 + master WP-S10 follow-up 冲突）
- 证据：`cargo test -j 1 -p aether-mcp` → `wp_s10_mcp_decompile.rs::mcp_decompile_reports_lossy` FAILED（exit 101），错误 `Unsupported AetherScript pipeline operation 'pocket'`。
- 归属：不是 WP-S2 的 delta（该测试/被测代码来自 `b625fdd`，不在 `69a5eae` 改动里）；是**分支合并方式**问题。
- 处理：见 C1。

### P2【中 · 报告口径】S05/S06 被写成 `fixed`，但产品层未接（尤其 S05）
- `REPORT.md:6` 报 `fixed = 2`。
- S05（OCCT 静默回退到解析折面）的修复只到 `HybridGeometryKernel` 的 `representation_honesty` 表
  （`tessellator.rs:43,57-62,282-296`），**产品没有读取点**；HTTP/MCP snapshot 无该字段
  （`aether-contracts/src/lib.rs:244-263`）。S06 的「阈值不可预测（8 孔精确/12 孔 FACETED）、面元数据与
  几何不符」也未动（REPORT 只做了「FACETED_BREP 必须 degraded + 原因」这一半）。
- 建议口径：`S05: 库层 fixed / 产品待 S12`；`S06: 导出通道 fixed，阈值/面元数据部分 resolved`。

### P3【中 · 报告措辞】「实测半径」不是几何反算；且「旧代码报请求值」与自家基线证据矛盾
- 实现：`healing.rs:166-175` 从产出的 `BRepFace` 读 `cylinder_radius_mm`；该字段是**构建时写进去的
  表面注解**——cutter 的圆柱面在 `healing.rs:651-658` 用 `radius: r` 标注，布尔后 `brep.rs:785`
  原样搬运。所以 `actual_radius_mm` = 二进制搜索得到的 `safe_r`（`healing.rs:139-149`），与「实际切出来
  的半径」同源，**不是**从顶点/三角面反算（没有拟合/测点到轴距离），也**不是**按请求值乘比例猜的。
- 矛盾点：`proven_red.json` 基线探针自证**旧代码** `warning.fallback_value_mm = 48.01368375001`，
  与实测圆柱半径 48.01368375001 **完全相同**（`baseline_probe_1.txt`）——即旧 warning 已经报的是
  实际应用半径，而不是请求半径 60。`proven_red.json` 的 defect 描述「reported the planner's radius」
  没有行为证据支撑；这条判据的 proven-red 是**编译红**（缺新 API），不是「数值说谎」的运行红。
- 测试自证性：`wp_s2_representation_honesty.rs:38-50` 的 `measured_blend_radii()` 与实现读的是**同一个
  字段**，断言 `|reported − measured| < 1e-9` 无法发现「注解半径 ≠ 真实几何」；能发现的只有「报 60」。
- 影响：符合「不得回显请求值」的验收，但不满足「实测（几何反算）」的措辞。若后续（WP-S4 下界不变量）
  要「实测半径」，需独立测量（体积/点到轴距离/布尔前后材料）。

### P4【中 · D17 accuracy 正确性】弦高上界公式只对 90° 边成立，非直角凸边会**低估**误差
- `healing.rs:477-482`：`arc_span_deg = π − acos(n1·n2)`；而 cutter 实际圆弧的圆心角是
  `θ = acos(n1·n2)`（`healing.rs:531-570` 的 `theta = cos_theta.acos()`）。对 90° 边两者相同（所以
  现有 fixture 全过）；对**尖角凸边**（θ>90°，内角<90°）公式给出的弧长偏小，弦高
  `r(1−cos(half_facet))` **偏小**，D17 声称的 accuracy 就偏乐观（不诚实方向）；对钝角边则偏保守。
- 现有 6 条判据的 fixture 全是直角（plate/box/L 形/八角柱），**未覆盖**非 90° 边的 fillet。
- 建议：要么改成 `θ`，要么用 `max(θ, π−θ)` 保守取大，并补一条非直角 fixture。

### P5【中低 · 测试设计】`edge_truncation_is_error_or_complete` 的「complete」分支不可达
- `wp_s2_honest_failures.rs:154-171`：`Ok((filleted,_))` 分支**无条件 panic**，没有检查
  `blend_faces == selected.len()`（它只是把计数打进 panic 文本）。破坏性验证 C（limit=1000）里 `Ok`
  真的出现了（panic 文本 `produced only 25 blend face(s)`），但用例不判断这是否已完整，仍按「silently
  dropped」判红。
- 影响：用例只能证明「必须 Err」，不能证明「or complete」；将来若实现完整 24 边会误杀（且 25 这个数
  本身也说明它没有验证「面数 == 边数」的口径）。

### P6【低 · 残留静默路径 / 死代码】
- chamfer 侧仍是「命中 0 条可加工边 → `Ok(base)`」的静默 no-op：`healing.rs:271-273`、
  `healing.rs:504-506`（S09 只覆盖 fillet，属既有行为，非本 WP 新增，但仍是不诚实出口）。
- legacy `apply_fillet_with_self_healing`（`healing.rs:254-262`）只回传 `report.warning`：当选择里「平面边 + 非平面边」混合且
  radius 未降级时，`warning=None`，被跳过的非平面边在旧出口看不到（新 report
  API 有记录，但产品不用它）——与修复前同语义，非回归。
- `representation_honesty(handle)` 无调用方（死通道）且 map 只增不减（随 handle 增长，未回收）。
- `actual_radius_mm` 取 `max(measured_radii)`（`healing.rs:174-175`），多面半径不一致时无提示。

### P7【低 · 未验证声明】OCCT segfault 抖动无日志证据
- REPORT §5.4 称全量 occt 多线程跑出现过 1 次 segfault；证据目录里**没有**该次日志（只有 `--test-threads=1`
  的绿日志 `green_kernel_occt_suite.txt`）。本次审查另做 3 次全量多线程重跑：3/3 绿、无 segfault。
- 结论：不能证实也不能证伪；不作为不可信理由，但建议 Lead 的 occt 门显式用 `--test-threads=1` 并留日志。

### 额外检查结论（均通过）
- **越界**：`69a5eae` 只改 `crates/aether-kernel/src/{healing,step_io,tessellator}.rs`、
  `crates/aether-lang/src/evaluator.rs`（仅降级/拒绝 hunk：`evaluator.rs:787-790,821-847`）、3 个新测试
  （`wp_s2_honest_failures.rs`、`wp_s2_representation_honesty.rs`、`wp_s2_fake_features.rs`）、
  `docs/evidence/waves/WP-S2/**`。**未碰契约**：`git diff bd767e2 69a5eae` 中无 `aether-contracts`、
  无 `T15.0b_contract.md`（与 REPORT §4 一致）。
- **既有测试**：`git diff master...HEAD` 下 `crates/**/tests/**` 只有 `A`（新增），无 `M`/`D`；
  新测试无 `#[ignore]`；无容差放宽。
- **假特征**：4 个 op 在求值器里确实没有实现（`grep route_tube_ybc/unfold_dxf/export_stp/sheetmetal_flange`
  仅命中拒绝分支与测试）；`sheetmetal/unfold` 的能力在 `aether-assembly`
  （`crates/aether-assembly/src/sheetmetal_3d.rs:19,127`）但 `aether-lang` 未依赖它，按 V3 §5.2 #4
  S 类可用显式拒绝消解；真实特征 `chamfer` 仍可求值（`wp_s2_fake_features.rs:76-80` 绿）。
- **凹边**：确实按真实凸性判断，不是匹配错误字符串——`healing.rs:313-318` 用
  `edge.convexity != EdgeConvexityTag::Convex`，凸性由 `brep.rs:861-872` 的有向二面角符号计算
  （WP-S3 已修）；L 形件 fixture 自证 `selected.len()` 非空并核对 12 条。
- **FACETED 标记**：真的写进了导出**文件字节**（`step_io.rs:611`；测试读文本断言
  `FILE_DESCRIPTION` 含 `DEGRADED`，`wp_s2_honest_failures.rs:223-230`、`wp_s2_representation_honesty.rs:193-200`），
  不是只在内存 JSON 加字段。
- **无新增静默降级**：新增的都是 `Err`（空选择/全不可加工/>12 边/4 假特征）或 `degraded` 标记；
  唯一可疑的「误杀」风险：`healing.rs:313-357` 新增「相邻面近相切 dot>0.95 跳过」，会让 15°–18° 的极钝
  `convex` 边从「尝试」变「跳过」；只在该选择其余边也不可加工时才会变成新 `Err`，属边缘风险（低）。

---

## ⑤ 未验证处（明确不猜）

1. **Gate-S 用例**：未生成/未运行（REPORT §5.3 自认；红线禁止本 WP 改 `tools/gate_s/**`）。C3 待 Lead/gate-build。
2. **当前 master 上的最终合并树未验证**：master 在审查期间前进到 `dca095a`（含 WP-K3 与 WP-S10 follow-up）；
   分支的 merge-base 仍是 `f5fe4b3`。本报告只在 branch HEAD 上跑；「master + WP-S2 delta」的组合树**未跑**。
3. **pre-merge 数字 59/12/74**：只有历史日志，未在 pre-merge 树上复跑（不影响 final 数字核对）。
4. **C1 的归因**：由分支/ master 的差异与 WP-S10 commit 标题确认了「旧 WP-S10 + master 修复」的机制，
   但**没有**逐行重建 `b625fdd` 独立树来复现「其自身树为何绿」（推测是 S3 凸性修复改变了反编译识别出的
   特征集，master 的 follow-up 标题 "merged-tree pocket interaction" 与此一致）。
5. **真实几何半径**：未写探针从网格顶点独立反算 blend 半径（红线不改代码/测试）；P3 结论基于代码路径。
6. **OCCT segfault**：无日志可查；只能报告本次 3 次多线程重跑均绿。
7. **全 workspace `--no-run`**：未重跑（只跑 kernel/lang/occt/app/mcp）；REPORT 的「全 target 编译」只有日志。
8. **`aether-kernel-occt` / `aether-assembly` / `aether-decompiler` crate 测试**：本次未跑（mcp 的 1 红与其无关）。

---

## 附：本次审查的复现命令（环境按任务书）

```bash
cd /g/newcad/.worktrees/WP-S2
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S2
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'

cargo test -j 1 -p aether-kernel --test wp_s2_honest_failures --test wp_s2_representation_honesty
cargo test -j 1 -p aether-lang --test wp_s2_fake_features
cargo test -j 1 -p aether-kernel            # 60 passed
cargo test -j 1 -p aether-lang              # 12 passed
cargo test -j 1 -p aether-kernel --features occt   # 76 passed
cargo test -j 1 -p aether-app               # 51 passed
cargo test -j 1 -p aether-mcp               # 29 passed / 1 failed (WP-S10 stale-line test)
cargo fmt -p aether-kernel -p aether-lang -- --check
cargo clippy -j 1 -p aether-kernel -p aether-lang --all-targets -- -D warnings
```
