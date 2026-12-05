# PHASE 16 交接文档：用多智能体把整个计划做完

> **读者**：接手本项目的下一个 Lead Agent（**无历史记忆**）。
> **本文件自包含**：读完它 + §7 列的 3 份文件，你就能开工，不需要问任何人。
> **基线**：`master @ f41ff8b`（工作树干净）。**生成时间**：2026-12-05。
> **任务**：用 sub-agent 多智能体协作，把 [`NEXT_ROUND_PLAN_V3.md`](./NEXT_ROUND_PLAN_V3.md) 的 **46 个工作包全部做完**，
> 直到 Gate-S 判据全绿、[`CAPABILITY_SCOPE.md`](./CAPABILITY_SCOPE.md) 的解禁台账每一条都有状态。

---

## 0. 你必须先建立的三个认知

1. **你不是来实现的，你是来指挥的。** 你负责：派单、合并、跑门禁、写结论、处理阻塞。具体实现由 sub-agent 做。
   你亲手写代码只允许两种情况：① 修一行就会红的门禁；② 写文档/报告。
2. **"完成"由判据定义，不由总结定义。** 每个 WP 的完成判据在 V3 §4；不绿就是没做完。代理说"已完成"不算数。
3. **诚实优先于漂亮。** 任何"做不到"必须变成显式错误或显式降级标签。返回成功但结果错（LIE）= 本轮直接判不通过。
   报数必须同时给 `fixed` / `resolved` / `not_covered` 三个数。

---

## 1. 项目是什么（最少必要背景）

| 项 | 值 |
|---|---|
| 项目 | AETHER-CAD：Rust 工作区，约 7 万行，10 个 crate + 1 个 React 前端 |
| 路径 | `G:\newcad`（Windows，MSYS2/Git-Bash 外壳） |
| 分支 | `master`，基线提交 `f41ff8b` |
| 内核 | 两套后端：**解析内核**（`aether-kernel`，精确特例）与 **OCCT**（`aether-kernel-occt`，真 B-Rep），由 `AutoKernel` 按操作路由 |
| 入口 | CLI + HTTP（`aether-app --serve`）+ MCP（24 工具）+ DSL `.aether` |
| 测试基线 | 默认构建 **241 passed**；`--features occt` **188 passed**；按测试名核对的既有基线 **178**（Phase 15A 前后必须一个不少） |
| OCCT | 8.0.1 预编译在 `G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`（473 MB） |

**它现在的真实位置**（不要说漂亮话）：

- 能做的中点是：**参数化解析单件 + 不带圆角/拔模、孔数 ≤8–12、单实体、只导几何**，体积能算到闭式解级（1e-15~1e-8）；
- 不能做的：真滚动球圆角（默认构建是折面）、多体装配导出、带尺寸工程图、STEP 导入、质量/惯量入口、NURBS/钣金/齿轮；
- **最严重的问题不是"不会"，是"错了还说成功"**：已实测 24+ 条静默错误（HTTP 200 + 错件/空件/旧件）。

**已经做完的**（Phase 15A，不用重做）：OCCT 后端接入（8 模块 63 测试）、`AutoKernel` 20 行路由矩阵、契约 D1–D16、
CI 的 `occt-check` 作业、82 件装配世界 2 的演示。

---

## 2. 现在在哪、下一步做什么

### 2.1 已完成（截至 `f41ff8b`）

| 内容 | 文件 |
|---|---|
| Phase 15A 交付 + 报告 + 工作档案 | `docs/PHASE15A_REPORT.md`、`docs/PHASE15A_WORK_ARCHIVE.md` |
| 四份独立审计（覆盖/可行性/工业口径/v2 复核） | `docs/evidence/plan_audit/*.md` |
| 冻结的缺陷登记表（63 条开放 + 9 条已修） | `docs/evidence/plan_audit/register.json` |
| 验收仪器规格 | `docs/evidence/plan_audit/GATE_S_SPEC.md` |
| **执行计划（唯一依据）** | `docs/NEXT_ROUND_PLAN_V3.md`（46 个 WP） |
| 策略版计划（v2，含数字推导，供查阅） | `docs/NEXT_ROUND_PLAN_V2.md` |
| v1（已废弃，仅历史） | `docs/NEXT_ROUND_PLAN.md` |

### 2.2 你的动作序列（照做）

```
第 1 步：读 §7 的 3 份文件（V3 / register.json / GATE_S_SPEC）
第 2 步：跑 §5.2 的基线命令，确认 241/188 与文档一致（不一致先查原因，不要开工）
第 3 步：建共享任务板：为 §4 的 46 个 WP 各建一个 task（write scope 见 V3 §4）
第 4 步：派 第 0 号代理 gate-build 做 WP0.2（Gate-S 仪器）—— 它必须先于所有"修好"类 WP
第 5 步：gate-build 交付后，跑一次 baseline，记下 `lie_count`（这是本轮唯一的对照起点）
第 6 步：按 §3.4 的波次派单；每波结束按 §3.6 合并、按 §3.5 审查
第 7 步：全部做完后跑 Gate-S full，写 docs/PHASE16_REPORT.md，按 §6.3 判定是否完成
```

### 2.3 两个已经拍板、你不要再改的决定

1. **范围声明已接受（临时）**：V3 §2.3 的 8 条排除写进 README，同时建 `docs/CAPABILITY_SCOPE.md` 的解禁台账——
   用户明确说"后续一定要优化掉"，所以**每条排除项都必须有 WP 编号和解禁条件**，不许只写"暂不支持"。
2. **B6 全量做**：WP0.3 要求先做 A（bundle 带 `schema` + 文档写明 AP214），再做 B（fork cadrum 设
   `write.step.schema=AP242DIS` 出真 AP242）。B 失败才回落 A，并在报告里写原因。

---

## 3. 多智能体作战体系

### 3.1 四个角色

| 角色 | 谁 | 职责 | 不许做 |
|---|---|---|---|
| **Lead** | 你 | 派单、合并、跑权威门禁、写波次报告、处理阻塞、维护任务板 | 不亲自实现（除一行级门禁修复） |
| **实现代理** | 每 WP 一个 sub-agent | 按 V3 §4 的动作做，交付四件套 | 不跨包、不改契约、不自己宣布完成 |
| **审查代理** | 每 WP 一个（无记忆） | 读代码+跑测试+破坏性验证（回滚看是否变红），给"可信/不可信 + 问题清单" | 不改代码、不修测试 |
| **测量代理** | 每波一个 | 跑 Gate-S、对比 baseline、只报数不修 | 不改用例、不放宽容差 |

### 3.2 隔离与并行（Phase 15A 已验证的模型）

```bash
# 每个 WP 一个 worktree（在主树执行）
git worktree add .worktrees/wp-s1 -b task/wp-s1 master

# 代理进入 worktree 后必须设私有 target 目录（否则串 rlib，15A 有 3 次独立复现）
cd G:/newcad/.worktrees/wp-s1
export CARGO_TARGET_DIR=G:/newcad/target/wt/wp-s1
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
cargo build -j 1
```

**硬性预算**（超了会 OOM/极慢）：
- 同时存在的 worktree **≤ 6**；同时进行的 cargo 构建 **≤ 2**（其余排队等）；
- 每个 worktree 的 target 约 8–12 GB，磁盘现有 **613 GB** 空闲，够用但每合并完就删；
- 内存是共享瓶颈：`cargo -j 1`（clippy 可 `-j 2`），**不许 `-j 8`**。

**合并**（在 `G:/newcad` 主树，由 Lead 执行，一次一个）：
```bash
git checkout master && git merge --no-ff task/wp-s1 -m "feat(wp-s1): ..."
git worktree remove .worktrees/wp-s1 --force
git branch -d task/wp-s1
git worktree prune
```

### 3.3 派单模型

1. **一个 WP 一个代理**，用 `subagent` 工具起，`name` 用 `wp-<id 小写>`（如 `wp-s1`）。
2. 每个 WP 在共享任务板建一条 task，写明 `write_scopes`（V3 §4 的 scope 列）；代理开工前 claim。
3. 提示词用 §4.4 的模板填占位符，**不要把整个 V3 贴给代理**（浪费上下文），让它按路径读。
4. 代理之间**不许互相通信**；一切协调经你转达。

### 3.4 波次编排（按 V3 §7 的依赖序）

| 波 | 派什么 | 并行度 | 说明 |
|---|---|---|---|
| **W0** | WP0.2（Gate-S）→ 然后 WP0.1/WP0.3/WP0.4 | 1 → 3 | Gate-S 必须先完成并出 baseline |
| **W1** | WP-S1、WP-S3、WP-S5、WP-S6、WP-K6、WP-D1（`server.rs` 与契约冲突的串行） | 4 | 都是小改、写范围不重叠 |
| **W2** | WP-S4（依赖 S3）→ WP-S7、WP-S11、WP-S2（依赖勘误）、WP-K1 | 3 | 语义链，串行为主 |
| **W3** | WP-K2→WP-K4→WP-K5；同时 WP-S8、WP-S9、WP-S10、WP-S12、WP-S13 | 4 | OCCT 主线 + 诚实支线 |
| **W4** | WP-D1→WP-D2；WP-D3、WP-D4、WP-D5；WP-K11 | 4 | 交付链 |
| **W5** | 档 2：WP-I1、WP-I2、WP-I4、WP-I6、WP-I10、WP-K10 | 5 | 工业化 |
| **W6** | 档 3：WP-K7→K8→K9、WP-I3、I5、I7、I8、I9、WP-D6 | 4 | 长期能力，做完才算"全部完成" |
| **W7** | WP-X1（Gate-S full）、WP-X2（文档重写）、最终报告 | 2 | 收尾 |

> **每波结束必须**：合并所有分支 → 跑 §5.2 全部门禁 → 跑 Gate-S fast → 写 `docs/evidence/waves/W<n>/REPORT.md`。
> 门禁红 → 回滚该波最后一个合并，让原代理修（不要 Lead 硬改）。

### 3.5 审查体系（不许省）

每个 WP 合并前，起一个**无记忆审查代理**（§4.5 模板）。它必须做三件事：
1. 读改动的代码，判断修的是不是根因（不是症状）；
2. 跑该 WP 的测试，并**做破坏性验证**：把修复的 hunk 回滚（`git stash` 或临时改回），确认测试变红，再恢复；
3. 检查是否偷放宽了断言/删了测试/改了容差。

**历史教训**：Phase 15A 的 15 份审查抓出过"体积不变量误杀合法凹圆角""open-shell 判定方向错"两条真缺陷——
审查不是形式，是唯一能挡住"看起来绿了"的机制。

### 3.6 门禁与合并（Lead 独占）

| 门 | 命令 | 通过条件 |
|---|---|---|
| 格式 | `cargo fmt --all -- --check` | exit 0 |
| 静态 | `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | exit 0 |
| 默认套件 | `cargo test -j 1 --workspace` | 241 全绿，且**既有 178 个测试名一个不少** |
| occt 套件 | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt` | 188 全绿 |
| Gate-S fast | `python tools/gate_s/run.py --fast` | `lie_count` 不高于上一波 |
| proven-red | 台账核对 | 每条新修复都有红→绿记录 |

**跑门禁时不许有任何代理在构建**（否则结果不可信）。跑完把日志重定向到 `docs/evidence/waves/W<n>/gates.log`。

### 3.7 失败与重启

| 症状 | 处置 |
|---|---|
| 代理**静默退出**（结束但零提交） | 用 `git log task/<wp> --oneline \| wc -l` 检测；**重启同一个代理名**，提示词改为"最小启动"：先写 5 行计划→立刻开始第一处改动（15A 遇到 2 次） |
| 代理**跑偏**（改了 scope 外文件） | 停掉，`git checkout -- <越界文件>`，重派并强调 write scope |
| 代理**三次修不过** | 不许硬试。让它写"阻塞报告"（现象/已试/判断/需要什么），你决定：改判据 / 拆 WP / 降级为显式拒绝 |
| **门禁红**且原因不明 | 先 `git bisect` 到具体 WP；不要整体回滚 |
| **契约冲突** | 停下，出勘误（WP0.1 的流程），不要自行打补丁 |
| 上下文快满 | 按 §4.8 写交接，把控制权交给下一个 Lead（不要硬撑） |

### 3.8 你的上下文预算

- 不要读大文件全文：用 `grep` 找行号 + `read` 读区间（本仓库有几份 400–700 行的报告，全文会烧掉预算）；
- 派单提示词 ≤ 80 行；让代理自己去读文件；
- 每波结束写一份 ≤ 30 行摘要存盘，别在对话里堆细节。

---

## 4. 提示词库（可直接复制）

### 4.1 【启动】用户贴给新会话的第一条提示词

```
你是 AETHER-CAD 项目的新一任 Lead，项目在 G:\newcad（Rust 工作区，master 分支）。
你的任务：用 sub-agent 多智能体协作，把整个计划全部做完，直到验收判据全绿。

第一步（不要跳读），按顺序读这 4 个文件：
1. docs/PHASE16_HANDOVER.md      —— 交接总纲：你的作战手册 + 全部提示词
2. docs/NEXT_ROUND_PLAN_V3.md    —— 46 个工作包 + 代理合规规矩（唯一执行依据）
3. docs/evidence/plan_audit/register.json —— 63 条开放缺陷登记表（验收分母）
4. docs/evidence/plan_audit/GATE_S_SPEC.md —— 验收仪器规格

读完先输出一份 ≤20 行的"我理解的现状 + 我准备先派哪几个包 + 会怎么验收"，等我确认后再派单。
纪律：你只派单/合并/跑门禁/写结论；每个工作包由一个 sub-agent 完成并由另一个无记忆代理审查。
```

### 4.2 【Lead 自述】开工前自检（你自己执行，不用贴）

```
□ 我读过 V3 全文与 register.json 的 63 条吗？
□ 我知道谁是关键路径（WP0.2 → S3 → S4 → K1 → K5 → D4 → X1 → X2）吗？
□ 我的第一个代理是 gate-build（WP0.2）而不是实现类 WP 吗？
□ 我知道合并只在主树、门禁只在无并发时跑吗？
□ 我知道"代理说完成"不算完成、要看判据吗？
若有一项否 —— 回去补，别开工。
```

### 4.3 【gate-build】WP0.2 任务书（第 0 号代理）

```
你是 gate-build，负责 AETHER-CAD 的 Gate-S 验收仪器。只做 WP0.2，做完即停，不做别的 WP。

## 环境
仓库 G:\newcad，master @ f41ff8b。你**不需要 worktree**（这是基础设施，直接在主树做），
但**不要动产品代码**（crates/**、apps/** 只读）。
每条 bash 命令前加：
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
注意：本机只有 `python`（3.12），**没有 python3**；不要用 `tee | tail`（SIGPIPE 会截断）。

## 先读
1. docs/evidence/plan_audit/GATE_S_SPEC.md（规格，含 13 种原子断言的 schema）
2. docs/NEXT_ROUND_PLAN_V3.md §3（四件套）与 §4.1 的 WP0.2 行
3. docs/evidence/deep_test/{models/,matrix.json,tools/dt.py}
4. docs/challenge_exam/{models/,tools/aether_http.py,steps_housing.json}
5. docs/evidence/plan_audit/register.json（63 条，每条都要能挂到至少一个用例）

## 要做的事（按序）
1. 建 `tools/gate_s/`：`run.py`（--fast ≤6min / --full ≤40min，两种构建各跑一遍）、`cases/`、`proven_red.py`。
2. 断言类型从 13 扩到 20（新增：degraded 标志、error_text、angle、edge_count、mass、inertia,
   bom_rows、interference_volume、min_distance、drawing_dim_count、handle_count、channel_available）。
3. 生成用例：A 从 matrix.json 的 66 行自动生成（期望体积 rel_tol + 表示 + 状态码）；
   B 从 steps 脚本生成 10 维 ≥24 条；C 手写 ≥35 条（24 条静默错误 + 5 条 Lead 探针 + 审计探针）。
4. proven-red 采集器：给定 commit + 用例 id，跑出 exit code 与输出摘要，写 proven_red.json。
5. 在 HEAD 上跑 baseline：`python tools/gate_s/run.py --fast --json docs/evidence/gate_s/report_baseline.json`。
6. 用 3 条已知 S 类（导出空载荷 / 求值失败仍 200 / 失败后旧快照仍可导出）验证它们**现在被标成 LIE**。

## 完成判据（逐条给命令+输出）
- `python tools/gate_s/run.py --fast` 能产出 JSON，且 `lie_count` 是具体数字（不是 null）；
- baseline 里上述 3 条 S 类确实为 LIE；
- `cases/` 里每个 register 条目 id 至少出现一次（脚本可核对：用例数 ≥ 63 - 已修 9 = 54）；
- 结论写进 docs/evidence/waves/W0/REPORT.md（五段模板见 V3 §3）。

## 红线
不改产品代码；不改既有测试；不删/reduce 任何既有断言；不用 python3；不用 tee|tail；
不 git commit 到 master（把你的产物留在工作树，Lead 来提交）。

## 交付
四件套 + REPORT.md + 给 Lead 的 ≤25 行汇报（格式见 V3 §5.4）。
```

### 4.4 【通用实现代理】模板（把 `{{}}` 换成实际值）

```
你是 {{WP_ID}} 的执行代理，负责 AETHER-CAD 的 `{{WP_TITLE}}`。只做这个 WP，做完即停。

## 环境（照抄执行）
1) 在主树建你的工作副本：
   git worktree add G:/newcad/.worktrees/{{WP_ID}} -b task/{{WP_ID}} master
2) 进入后每条命令前加：
   export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
   export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
   export CARGO_TARGET_DIR=G:/newcad/target/wt/{{WP_ID}}
   export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
   cargo 一律 -j 1（clippy 可 -j 2）。
3) 本机只有 `python`（3.12），没有 python3；不要用 `tee | tail`（SIGPIPE 截断）——先把输出重定向到文件再读。

## 先读（不要让人转述）
- docs/NEXT_ROUND_PLAN_V3.md 的 §3（四件套）、§5（红线）、§4 表里 {{WP_ID}} 那一行
- {{RELATED_DOC_OR_CODE}}（本 WP 的根因证据；按 §4 的"动作"里提到的文件读）
- docs/evidence/plan_audit/register.json 里与 {{WP_ID}} 相关的条目（id 见 V3 §4 的"覆盖 K"列）

## 开工第一步（必须做，否则算未开工）
跑一次该 WP 的失败用例，确认它**现在是红的**，把 commit sha + 退出码 + 输出摘要写进
docs/evidence/waves/{{WP_ID}}/proven_red.json。这是"修好了"的唯一证据。

## 动作（逐条，对应 V3 §4 的行）
{{ACTIONS}}

## 完成判据（机器可判，逐条给命令+输出）
{{CRITERIA}}

## 红线（违反任一条 = 交付作废）
1. 不放宽断言、不删/跳既有测试、不改容差；要改期望值必须在报告里写理由 + 证据。
2. 不碰契约（aether-contracts / T15.0b_contract.md），除非本 WP 就是 WP0.1；遇冲突停手上报。
3. 不改 Gate-S 基线用例。
4. 不把"显式拒绝"当"修好"（M 类能力缺失必须真做出来）。
5. 不越界改文件：只允许动 {{WRITE_SCOPE}}。
6. 不在 master 上提交；只提交到 task/{{WP_ID}} 分支。
7. 不自己宣布完成，由 Lead 跑门禁 + 审查代理签字。

## 交付（四件套 + 报告）
1) 代码/文档改动（限 {{WRITE_SCOPE}}）；2) 测试（新增数 ≥ 本 WP 覆盖的 K 条数）；
3) proven_red.json；4) docs/evidence/waves/{{WP_ID}}/REPORT.md（五段：做了什么/判据自检/proven-red/
   影响面/未解决）+ Gate-S 用例。最后给 Lead 一条 ≤25 行汇报（V3 §5.4 格式）。

## 失败处置
同一判据连续 3 次修不过 → 停手，写"阻塞报告"（现象/已试/判断/需要什么），不要硬猜、不要改判据。
```

### 4.5 【审查代理】模板（每个 WP 一个，无历史记忆）

```
你是独立审查代理（无项目历史记忆，不认识作者）。任务是审计 `{{WP_ID}}` 的合并请求是否可信。

## 对象
分支 `task/{{WP_ID}}`（worktree: G:/newcad/.worktrees/{{WP_ID}}），基线 master @ {{BASE_SHA}}。
它声称完成了 `docs/NEXT_ROUND_PLAN_V3.md` §4 中 {{WP_ID}} 那一行的判据。

## 你要做的三件事（缺一不可）
1. **读代码判根因**：改动是否命中该 WP 声称的根因？还是只压住了症状？给出文件:行号证据。
2. **跑判据**：按 §4 该行的"完成判据"逐条复跑，记录命令与输出。
3. **破坏性验证**：把修复的 hunk 回滚（git stash 或临时改回），确认对应测试变红；恢复后再跑一次确认变绿。
   没有变红 = 这条测试证明不了任何事，直接判不通过。

## 额外检查（这些是历史踩过的坑）
- 是否放宽了断言/容差、删了测试、把测试改成 ignore？→ 对比 master 的测试文件 diff。
- 是否越界改了 {{WRITE_SCOPE}} 以外的文件？
- 是否把"拒绝"包装成"修好"（M 类条目）？
- 是否引入新的静默降级（返回成功但值不对）？
- 两个后端（默认/--features occt）行为是否都符合该 WP 的声明？

## 输出
写 docs/evidence/waves/{{WP_ID}}/REVIEW.md，含：
① 判定：可信 / 有条件可信（列条件）/ 不可信（列阻塞项）；② 逐条判据的复跑结果表；
③ 破坏性验证记录（回滚哪个 hunk、哪个测试变红）；④ 问题清单（按严重度，每条给文件:行号）；
⑤ 你无法验证的地方（明确写"未验证"，不要猜）。
最后给 Lead 一条 ≤15 行消息：判定 + 阻塞项数 + 最严重的一条。
红线：不改代码、不修测试、不提交。你只出结论。
```

### 4.6 【测量代理】Gate-S 实测（每波一个）

```
你是测量代理。只跑仪器、只报数，不修任何东西。

## 要做
1) 在 master 上（确认无并发构建）跑：
   python tools/gate_s/run.py --fast --json docs/evidence/waves/{{WAVE}}/gate_s.json
2) 与上一波/基线对比：pass / refused / lie / unknown 四个数的变化；LIE 清单逐条列出。
3) 抽查 3 条 PASS 用例，确认断言真的在验东西（不是空断言）：
   把期望值改成一个明显错的值，确认用例变红，然后恢复。
4) 把对比表写进 docs/evidence/waves/{{WAVE}}/GATE_S.md。

## 输出（给 Lead ≤15 行）
pass/refused/lie/unknown 四个数（本波 vs 上波）；新增 LIE 条数；抽查是否有效；结论一句话。
红线：不改用例、不改容差、不改产品代码。
```

### 4.7 【波次收尾】Lead 自己执行（不用发给别人）

```
1. 确认该波所有代理都已退出（list_agents 无 running）。
2. 逐个合并（一次一个，合并后立刻跑 §5.2 门禁；红就回滚这个合并）。
3. 跑 Gate-S fast，记录四个数与 LIE 清单。
4. 起审查代理审这一波最危险的 2 个 WP（不是全部——审查代理也要花成本）。
5. 写 docs/evidence/waves/W{{n}}/REPORT.md：合并了哪些 WP、门禁结果、Gate-S 变化、
   LIE 变化、下一波解锁了谁、有没有要升级给用户的决策。
6. 更新任务板：本波 WP 标 completed，解锁的 WP 标 ready。
7. 清理 worktree 与 branch（git worktree remove + git branch -d）。
```

### 4.8 【交接】上下文快满时写给下一个 Lead

```
你是 AETHER-CAD 项目的新一任 Lead，接手正在进行的 Phase 16。
先读：docs/PHASE16_HANDOVER.md（总纲）、docs/NEXT_ROUND_PLAN_V3.md（46 个 WP）、
      docs/evidence/waves/ 下最近 3 份 REPORT.md（进度）。
当前状态：master @ {{SHA}}；已完成 WP：{{LISTED}}；正在跑：{{INFLIGHT}}；下一波：{{NEXT_WAVE}}。
门禁现状：fmt={{}} clippy={{}} default={{}} occt={{}} Gate-S lie={{}}.
已知阻塞：{{BLOCKERS}}。
你的第一步：{{NEXT_ACTION}}。
纪律：按 HANDOVER §3 派单/合并/审查；不要相信"代理说完成"，只看判据。
```

### 4.9 【阻塞升级】写给你的上级（用户）

```
【需要决策】{{一句话问题}}
现象：{{实测}}（命令 + 输出摘要）
已试：{{尝试与结果}}
影响：{{不解决会卡住哪些 WP}}
选项：A {{...}} / B {{...}} / C {{...}}（各自代价与风险）
我的建议：{{X}}，因为 {{证据}}。
```

### 4.10 反例提示词（**不要这么写**，这些会让代理偷懒）

| ❌ 错误写法 | 为什么坏 | ✅ 正确写法 |
|---|---|---|
| "把圆角修好" | 没有判据，代理会改到"看起来对" | "让 `fillet(r=6)` 在 100×80×50 盒上体积=393181.662±1e-6，且 STEP 含 `MANIFOLD_SOLID_BREP`" |
| "全面测试一下" | 无法验收 | "跑 Gate-S --full，报 pass/refused/lie/unknown 四个数" |
| "注意不要破坏既有功能" | 空话 | "既有 178 个测试名一个不少，用 test-name 台账核对" |
| "如果做不到就拒绝" | 会被滥用成"全都拒绝" | "S/A 类可拒绝但必须带原因+替代路径；M 类必须做出来（拒绝不算）" |
| "大概需要几天" | 不影响交付 | 不问时间，只问判据是否全绿 |
| 把整个计划文件贴进提示词 | 烧上下文、代理抓不住重点 | 给路径 + 只说本次的判据 |

---

## 5. 环境与坑

### 5.1 环境变量块（每个代理都要）

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target            # 主树；worktree 里换成自己的
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
```

### 5.2 基线命令（开工/每波必跑）

```bash
cd /g/newcad
git log --oneline -1 && git status --porcelain          # 应为 f41ff8b / 空
cargo fmt --all -- --check                              # exit 0
cargo clippy -j 2 --workspace --all-targets -- -D warnings   # exit 0
cargo test -j 1 --workspace                             # 241 passed / 0 failed
cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt   # 188 passed
python tools/gate_s/run.py --fast                       # 四个数
```

### 5.3 已知陷阱（15A 用血换来的，逐条照做）

1. **共享 `CARGO_TARGET_DIR` 跨 worktree → 串 rlib**，表现为"我的测试连的是别人的库"。每个 worktree 必须私有 target。
2. **`tee | tail` 会 SIGPIPE 截断 cargo 输出**，曾把 32/188 误报成 14/325。先重定向文件再读。
3. **`python3` 不存在**，只有 `python` 3.12（带 PyYAML）。
4. **内存共享**：`cargo -j 1`；同机最多 2 个构建；否则 commit charge 打爆（曾出现 mmap 1455 错误）。
5. **`cargo` 升级/陈旧二进制会让"字节对比"失效**：比较两构建差异必须用功能判别（如 `/api/export/igs` 501 vs 200），不要比字节。
6. **代理会静默退出**（结束但零提交）：检测 `git log task/<wp> --oneline | wc -l`，为 0 就重启。
7. **代理会"顺手"改 scope 外文件**：合并前看 `git diff --stat`，越界就退回。
8. **测试断言会被"改绿"**：审查代理必须做破坏性验证（回滚看是否变红）。
9. **OCCT 构建慢**（真实零件 83–177 s），别在 fast 门禁里跑重件。
10. **`--features occt` 下 HLR/IGES 通道是 501**（设计如此，D14），不是 bug；WP-K5 会修。
11. **契约文件不许乱改**：`docs/evidence/T15.0b_contract.md` 的 D1–D16 是两份后端行为的唯一约定，改要出勘误。
12. **82 件装配演示绕过新内核**（写死路径），改内核不会影响它的字节输出；别把它的"逐字节相同"当成通过证据。
13. **`/api/evaluate` 默认带全量网格（24 MB）**：测性能要用 `include_mesh=false`。
14. **Windows 路径**：bash 里用 `/g/newcad`，传给 exe 的路径用 `G:/newcad`。
15. **git 会把 LF 转 CRLF 并告警**：正常，不用管。

---

## 6. 验收与报数

### 6.1 三个数 + 一个硬门

| 数 | 定义 | 目标 |
|---|---|---|
| `fixed_ratio` | 真修好 / 在范围内条目（分母 = 63 − 显式排除 11 = **52**；已修的 9 条本就不在 63 条里） | 越高越好，不承诺值 |
| `resolved_ratio` | 修好 **或** 显式拒绝（仅 S/A/R/D）/ 同上 | **≥90%** |
| `not_covered` | 未覆盖清单（逐条列 id） | 必须给出，不许隐藏 |
| `lie_count` | 返回成功但错（S 类） | **= 0（硬门，一票否决）** |

工业侧：`must_attained ≥31/35`、`weighted ≥75%`；**加权 85% 的达成点在档 3（WP-K8/K9/K10 做完）**。

### 6.2 Gate-S 用法

```bash
python tools/gate_s/run.py --fast     # 每次合并前，≤6 min
python tools/gate_s/run.py --full     # 每波结束 / 收工，≤40 min，两构建
```
输出 `{pass, refused, lie, unknown}` 与 JSON。**报告只能引用 JSON 的数字**，不许手写。

### 6.3 "整个计划完成"的定义（用户要的终点）

1. V3 §4 的 **46 个 WP 全部**有 `REPORT.md` + `REVIEW.md`（审查判定"可信"或"有条件可信且条件已满足"）；
2. 档 1 完成判据全绿，且 `lie_count == 0`；
3. 档 2/档 3 的 WP 也全部执行完毕（这是用户明确要求的"全部完成"；若某条确实不可行，必须有
   **带证据的"不可行结论"** + 替代方案 + 写进能力声明，而不是跳过）；
4. `docs/CAPABILITY_SCOPE.md` 的解禁台账每条都有状态（已解禁 / 未解禁 + 原因）；
5. Gate-S `report_final.json` 的四个数与 `docs/PHASE16_REPORT.md` 的叙述一致（差一个数都算没完成）；
6. 默认 241 + occt 188 + 新增测试全绿，既有 178 测试名一个不少。

### 6.4 四种"假完成"，见到就退回

| 假完成 | 识别方法 |
|---|---|
| 代理说"已完成"但判据没跑 | 报告 §2 没有"命令 + 输出" |
| 测试绿是因为断言被放宽 | diff 测试文件；回滚 hunk 不复现红 |
| 覆盖率靠"拒绝"凑 | `fixed_ratio` 与 `resolved_ratio` 差距过大（>40 pt）且都是 M 类 |
| 把"没覆盖"的条目从分母删掉 | 分母条目数 < 43，或 register 里条目被标 excluded 却没有解禁台账行 |

---

## 7. 文件地图（你只需要这些）

| 文件 | 作用 | 什么时候读 |
|---|---|---|
| `docs/PHASE16_HANDOVER.md` | **本文件**：作战手册 + 提示词 | 开工时 |
| `docs/NEXT_ROUND_PLAN_V3.md` | **唯一执行依据**：46 个 WP + 判据 + 合规规矩 | 每次派单前 |
| `docs/evidence/plan_audit/register.json` | 63 条缺陷登记表（验收分母） | 派单与收工时 |
| `docs/evidence/plan_audit/GATE_S_SPEC.md` | 验收仪器规格 | 建仪器时 |
| `docs/evidence/plan_audit/{COVERAGE_AUDIT,FEASIBILITY_AUDIT,INDUSTRIAL_BAR,PLAN_V2_VERIFICATION}.md` | 四份独立审计（数字来源、为什么这么排） | 有疑问时查 |
| `docs/PHASE15A_REPORT.md` / `_WORK_ARCHIVE.md` | 上一阶段做了什么、踩了什么坑 | 怀疑"这功能是不是已经有了"时 |
| `docs/evidence/T15.0b_contract.md` | 内核契约 D1–D16（+ 将来的 v3 勘误） | 改内核行为前 |
| `docs/evidence/deep_test/` | 74 模型 + 66 行矩阵 + 工具（Gate-S 语料 A） | 建仪器 / 复现缺陷 |
| `docs/challenge_exam/` | HTC180 考题 14 模型 + HTTP 驱动（语料 B） | 建仪器 / 交付验收 |

---

## 8. 当前状态快照（2026-12-05 23:10）

| 项 | 状态 |
|---|---|
| HEAD | `f41ff8b`，`master`，工作树干净，无残留 worktree |
| 已完成 | Phase 15A（OCCT 接入）；四份独立审计；v3 计划；Gate-S 规格 |
| **未开始** | **WP0.2 起，全部 46 个 WP 一个都没做** |
| 已有资产 | 241/188 测试、74 个测试模型、考题模型、`target/audit-a/` 两个保留二进制（默认/occt） |
| 磁盘 | 613 GB 空闲（worktree + target 够用） |
| 工具链 | rustc/cargo 1.99.0、Python 3.12.10、OCCT 8.0.1 预编译在位 |
| 待用户确认 | 无（范围声明已接受；B6 已定"两条都做"） |

**下一个动作（如果你现在就要开工）**：
1. 跑 §5.2 的基线命令；
2. 派 §4.3 的 `gate-build`（WP0.2）；
3. 它交付后跑 baseline，把 `lie_count` 记进 `docs/evidence/gate_s/report_baseline.json`，然后按 §3.4 开 W1。

---

*本文件由 Phase 15A 的 Lead 在 `f41ff8b` 上生成。计划本身不含时间估计：执行由 AI 代理并行推进，完成由判据定义。*
