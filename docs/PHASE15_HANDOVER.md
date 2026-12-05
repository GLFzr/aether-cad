# Phase 15A 交接文档（给下一个对话的 Lead 代理）

> **这份文档怎么用**：把整个文件发给下一个对话的代理（或让它 `read` 本文件）。文档第 0 节是给它的开机指令；第 7 节是**可直接复制粘贴的 subagent 提示词**；第 8–11 节是验收与停损。
> **生成时间**：2026-12-04 · **基准 commit**：`8cb8fc7`（`master` 分支，工作树干净）
> **本文档目标**：让一个**没有任何历史记忆**的代理，用 **subagent 方式**把 Phase 15A 从 T1 做到 T11，且每一步都有可复核的证据。
> **事后补充**：本阶段已执行完毕（`master @ 59d44fa`），完整的工作档案见 `docs/PHASE15A_WORK_ARCHIVE.md`；交付结论见 `docs/PHASE15A_REPORT.md`。

---

## 0. 给接手代理的开机指令（用户可直接把这段连同全文发过去）

```text
你是 AETHER-CAD 项目 Phase 15A 的接手 Lead（根代理）。你没有历史记忆，全部上下文都在
`G:\newcad\docs\PHASE15_HANDOVER.md`（本文件）。请按顺序做：

1. 完整读本文件（尤其 §2 硬约束、§5 执行协议、§7 提示词、§8 验收）。
2. 读 `G:\newcad\docs\evidence\T15.0b_contract.md`（契约 D1–D16，不可改）与
   `G:\newcad\docs\superpowers\plans\2026-12-03-phase15a-occt-kernel.md`（计划 v2，14 个任务）。
3. 跑 §3 的"开工前 10 分钟 bootstrap"，确认环境、git 状态、OCCT 预编译目录。
4. 按 §6 的波次推进：**每个任务派一个 `subagent`**（提示词在 §7），任务完成后派一个**全新**
   `subagent` 做审查（提示词在 §7.15），PASS 后由你合并并跑受影响范围的门禁。
5. 每完成一个任务，更新 §12 的进度表，并把证据 `docs/evidence/T<ID>.log` 提交进 git。
6. 全部 14 个任务完成后，按 §9 做最终验收，产出 `docs/evidence/T11.log` 与总结。

纪律（违反任何一条就算失败）：
- 你是 Lead：**子代理说的每一句话你都要自己复核**（本项目历史上 8 次复核里有 4 次与子代理自报不符）。
- **不许放宽任何既有断言/容差**；既有 178 个测试在默认构建下必须一字不改地全绿。
- **不许伪造数据**。跑不通就写跑不通，并说明卡在哪。
- 同一时刻最多 3 个 cargo 进程；所有 cargo 命令 `-j 1`（clippy 例外 `-j 2`）。
- 不要重做评审（别人已经做完了，见 §4）；不要做 82 件装配迁移（那是 Phase 15C）。
```

---

## 1. 30 秒上下文

**AETHER-CAD 是什么**：`G:\newcad` 下的 Rust CAD 系统（9 个 crate，约 5.9 万行），能解析 `.aether` DSL、构建参数化实体、导出 AP242 STEP、跑 82 件汽车/航发/跑车装配、有 MCP + HTTP + React 工作台。

**审计结论**（两次独立无上下文评估收敛）：**不是成熟的工业软件，TRL 4–5**。真实身份是"参数化棱柱/回转单件建模器 + 诚实的 AP242 STEP 导出 + 若干可信分析工具"，覆盖设计所工作量 5–10%，交付图纸链路 0%。考试评分 **C−**。

**三个致命缺陷**（都经过实测复现）：
1. 圆角是**折面近似**（`arc_steps = 2`，R6 偏差 0.457 mm，G1 断裂 22.5°；凹圆角静默 no-op）；
2. 抽壳**导出写原体**（内存 49,792 mm³ → STEP 400,000 mm³，8 倍；已修但同类问题无门禁）；
3. **完全没有惯量**（`grep -r inertia` = 0）。

**根因**：解析内核只能表达 4 类求交，做不到通用 B-rep。**结论：换内核**。

**已定路线（用户拍板：路线 A）**：内核换成 **OpenCASCADE**，但**保留全部上层**（trait / DSL / MCP / HTTP / UI）。绑定库选 `cadrum 0.9.2`（MIT，预编译静态 OCCT 8.0.1，本机无需 CMake/C++ 工具链）。

**Phase 15A 的准确范围（经过 3 轮评审后收敛）**：**只做"世界 1"**——经过 `GeometryKernelTrait` 的 DSL/MCP 路径。把**圆角、倒角、抽壳、指标（含惯量）、水密判定、导出**这六件事换成 OCCT 权威，并建立"导出往返一致性"门禁。

**为什么不做 82 件装配（世界 2）**：
- 三个装配构建器（`chassis.rs` / `porsche911.rs` / `turbofan_engine.rs`）**不经过 trait**——`grep HybridGeometryKernel crates/aether-app/src/` = **0**。它们直接调 9 个自由函数并返回 `BRepSolid`。
- 82 件里 chassis/turbofan **零**次 fillet/shell，porsche 各 1 次 → **三个致命缺陷不在世界 2**。
- 迁移会撞上：不相交并集 `Err NotOne(n)`、`union(a,a)` 直接报错、`exact_brep_parts` 语义归零、6 个测试文件 + 2 个 fixture 返工。
→ **整体移到 Phase 15C**（计划 §7 已经写好了新的机制和估算）。

**预计规模**：Phase 15A = **14 个任务，15–20 天**（估时未经验证；T1 完成后重估一次）。

---

## 2. 绝对硬约束

### 2.1 环境（每一条都踩过坑）

| # | 约束 | 为什么 / 怎么做 |
|---|---|---|
| E1 | **Rust 1.99.0**，在 `/c/Users/zsfzr/.cargo/bin` | 每个 shell 先 `export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"` |
| E2 | **所有 `cargo build/test` 必须 `-j 1`**（clippy 用 `-j 2`） | 本机 commit 余量在 1.8–8.9 GB 之间波动；默认并行度会让 rustc 以 `memory allocation of 2097152 bytes failed` 退出。**同一时刻最多 3 个 cargo 进程** |
| E3 | **`TMP` / `TEMP` 必须是 Windows 路径** | `export TMP='G:\newcad\target\tmp' TEMP='G:\newcad\target\tmp'`。POSIX 路径 → MSVC 链接器 `LNK1104` |
| E4 | **`OCCT_ROOT` 必须预置** | 见 §3 的 bootstrap。不预置 → 首次构建从 GitHub 拉 37 MiB 压缩包 + 解压 473 MB，本机约 **24 分钟**（慢，不是挂） |
| E5 | **`cadrum = "=0.9.2"` 精确 pin，禁止启用 `source` feature** | `source` 会下载 OCCT 源码 + CMake 构建，本机没有 cmake/ninja。OCCT 实际版本 **8.0.1**（不是 8.0.0） |
| E6 | **共享 target 目录** | `export CARGO_TARGET_DIR=G:/newcad/target`（所有 worktree 共用，避免每个 worktree 冷编译一遍 OCCT；cargo 自带锁） |
| E7 | 磁盘 / 内存 | G: 盘 ~800 GB 空闲；28 核 31.8 GB RAM；机器上常驻 31 个 CATIA 进程，**永远不要调用 `Quit()`** |

**可复制的环境前缀**（每个 subagent 的提示词里都已内嵌）：

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'
export TEMP='G:\newcad\target\tmp'
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target
```

### 2.2 工程纪律（比环境更重要）

1. **不得放宽任何既有断言或容差。** 新增能力必须配**负向对照**（证明这个测试在修好之前会失败）。
2. **默认构建必须与今天完全一致**：`cargo test -j 1 --workspace` 在无 feature 时必须让**既有 178 个测试**全绿、一字不改。OCCT 路径用 feature `occt`（默认关闭）单独测。
3. **不许伪造/估算"实测值"**。任何"实测"必须能在 `docs/evidence/` 里找到原始输出。跑不通就写跑不通。
4. **一个任务一个 commit**，只 `git add` 自己改的文件，**永远不 `git add -A`**。
5. **Lead 必须独立复核子代理的每个结论**（历史上 8 次复核有 4 次与自报不符：例如"已完成迁移"实际没改、测试数对不上、把 no-op 当成成功）。
6. **不得让两套几何都当权威**：句柄在哪个后端，就以那个后端为准（契约 D10/D16）。
7. **OCCT 返回 `Ok` 也算可疑**：每次成功都要用独立的量值不变量（体积 / bbox / 往返一致）再验一次。已知有 `shell` 静默 no-op、布尔静默截断、STEP 解析静默空实体三类。
8. **不许改契约 D1–D16**。发现不成立 → 停下来记录，找用户。

---

## 3. 开工前 10 分钟的 bootstrap（命令级）

```bash
cd /g/newcad
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'
export TEMP='G:\newcad\target\tmp'
export CARGO_TARGET_DIR=G:/newcad/target

# 1) git 状态：应当是 master、工作树干净、HEAD >= 8cb8fc7
git rev-parse --short HEAD && git status --porcelain && git branch --show-current

# 2) 准备 OCCT 预编译目录（473 MB，只需做一次；不进 git）
mkdir -p /g/newcad/target/occt-prebuilt
if [ ! -d /g/newcad/target/occt-prebuilt/occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD ]; then
  SRC=/g/newcad/target/spike-occt/target/occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD
  if [ -d "$SRC" ]; then
    cp -r "$SRC" /g/newcad/target/occt-prebuilt/
  else
    # 兜底：target/ 被清过时，让 cadrum 自己下载一次（37 MiB 包 → 解压 473 MB，本机约 24 min）。
    # 下载完它会落在 $CARGO_TARGET_DIR/occt-8_0_1_rev4-*/，把它 cp 到 target/occt-prebuilt/ 即可。
    echo "WARN: 没有预置 OCCT，T1 首次构建会慢约 24 分钟（正常，不是挂死）"
  fi
fi
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
du -sh "$OCCT_ROOT"     # 必须是 ~473M

# 3) 基线：既有 178 个测试必须全绿（约 102 s，热 target）
cargo test -j 1 --workspace 2>&1 | tee /g/newcad/docs/evidence/T0b_baseline.log | tail -5

# 4) 注意：此刻仓库里还没有任何 crate 依赖 cadrum（那是 T1 才建的）。
#    所以不要用 `cargo build -p aether-kernel` 来验证 OCCT——它不会编 cadrum。
#    cadrum 能否编译，由 T1 的 Step 1（建 crate 后 `cargo build -p aether-kernel-occt`）验证。
#    如果你想现在就确认工具链，用评审时留下的独立 spike crate：
#    (cd /g/newcad/target/spike-occt && cargo build -j 1)   # 约 2 分钟；若开始下载说明 OCCT_ROOT 没生效
```

**基线应该是**：178 passed / 0 failed（`docs/evidence/plan_review/R6_workspace_test.log` 有记录，102 s）。若数字变了 → 先查为什么，不要继续。

**然后创建工作目录约定**（每个任务一个 worktree）：

```bash
git worktree add .worktrees/t1 -b task/t1     # 每个任务一个，任务合并后删除
```

---

## 4. 权威文件地图（读这些，别读别的）

| 文件 | 作用 | 必读程度 |
|---|---|---|
| `docs/PHASE15_HANDOVER.md` | **本文档**：执行协议 + 全部提示词 + 验收 | ★★★ 全文 |
| `docs/evidence/T15.0b_contract.md` | **契约 v2（D1–D16）**，不可改。所有实现细节的依据 | ★★★ 全文 |
| `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md` | **计划 v2**：14 个任务的总表、依赖、波次、每任务详细 brief | ★★★ 全文 |
| `docs/PHASE15_PLAN_STATE.md` | 一页纸现状（范围/为什么/硬事实） | ★★ 开工前读 |
| `docs/evidence/plan_review/CADRUM_API_SURVEY.md` | **cadrum 0.9.2 API 手册**（852 行）。写代码前查它，别凭记忆 | ★★★ 按需 |
| `docs/evidence/plan_review/PLAN_REVIEW.md` | 第一轮评审（B1–B12 + §9/§10 收口） | ★ 查证据时用 |
| `docs/evidence/plan_review/PLAN_REVIEW_2.md` | 第二轮评审（S1–S11、数值复核、trait 覆盖表、测试冲突表） | ★★ 写 T5/T5.5/T6.5 前读 |
| `docs/evidence/plan_review/PLAN_REVIEW_3.md` | 第三轮验收（含 `## 8.` `## 9.` 修订复核，判定"可以开工"） | ★★ 开工前读 §8/§9 |
| `docs/evidence/plan_review/R*_*.log` | 实测日志：冷构建 / 布尔 / id / 桥 / 178 基线 | ★★★ 数字来源 |
| `docs/superpowers/specs/2026-12-03-phase15-industrial-kernel-design.md` | 规格（§5.1 修订、§7 的 16 条契约摘要） | ★★ 背景 |

**不要重做的事**（已经做完了，重做只是浪费时间）：
- 不要再评审计划（3 轮已过，判定可开工）。
- 不要再探 OCCT/cadrum 能力（`CADRUM_API_SURVEY.md` 已有，含证据行号）。
- 不要重新测冷构建 / 布尔 / id / 桥（`R*_*.log` 已有）。
- 不要迁移 82 件装配（Phase 15C）。
- 不要碰 CATIA（只有 T11 的可选复验会用到，且本阶段不要求）。

---

## 5. 执行协议（Lead 与所有 subagent 共同遵守）

### 5.1 一个任务的完整生命周期

```
① 建 worktree：  git worktree add .worktrees/t<N> -b task/t<N>
② 派实现者：      subagent 提示词见 §7.<N>（每个都是自包含的）
③ 实现者回报：    Lead 检查它是否真的改了文件、跑了门禁、贴了原始输出
④ 派审查者：      全新 subagent（§7.15 模板），不许参与过这个任务的实现
⑤ 审查 PASS：     Lead 在主树 git merge --no-ff task/t<N>，跑受影响范围门禁
   审查 CHANGES： 把问题回传实现者，改完再审查（第 ② 步循环）
⑥ 落证据：        确认 docs/evidence/T<N>.log 已在 commit 里
⑦ 更新进度表：    §12
```

### 5.2 派发 subagent 的规矩

- **每个任务一个 `subagent`**，用 `name` 参数起唯一名字（`t1-impl`、`t2-impl`…），方便后续 `send_message` 追问。
- 实现者的提示词**必须包含**：环境前缀、它只能写的文件清单（写域）、TDD 步骤、必须断言的数字、门禁命令、证据与 commit 要求、汇报格式、以及"契约哪几条与它有关"。
- **不要给实现者"自由发挥"的空间**：它能改的文件是固定的；要改别人的文件必须停下来报告。
- 审查者提示词见 §7.15，**必须是全新 subagent**（不带实现者的上下文）。
- 并发：同一波次最多 **3 个**实现者；所有 cargo 都 `-j 1`。

### 5.3 Lead 自己的验收动作（不能省）

合并前，Lead 必须自己跑一遍：
```bash
cd /g/newcad
git log --oneline -3                     # 确认 commit 存在、message 规范
git show --stat HEAD                     # 确认只改了声明的写域
git show HEAD -- <关键文件> | head -80    # 抽查关键实现（不许只看子代理的总结）
cargo fmt --all -- --check
cargo clippy -j 2 -p <受影响 crate> --all-targets -- -D warnings
cargo test -j 1 -p <受影响 crate>         # 子代理声明的计数必须能复现
```

**任何一条对不上 → 不合并，打回。**

### 5.4 合并

```bash
cd /g/newcad
git merge --no-ff task/t<N> -m "merge task/t<N>: <一句话>"
cargo test -j 1 --workspace 2>&1 | tail -3      # 既有 178 仍必须全绿
git worktree remove .worktrees/t<N>
```

冲突由 Lead 解决，**不许让两个子代理互相 rebase**。

---

## 6. 任务清单与波次

| 波次 | 任务 | 依赖 | 一句话 |
|---|---|---|---|
| 1 | **T1** | — | 建 `aether-kernel-occt` crate：句柄表 + 图元 + id 映射 + trait 扩展（6 个新方法）+ OCCT 的 `solid_metrics` + `mirror`/`translate` + 冷构建配方 |
| 2 | **T2 ∥ T3 ∥ T4** | T1 | 布尔/IO/水密边界 ∥ 圆角/倒角/抽壳 ∥ 语义选择器（11 谓词 + `resolve_edges`） |
| 2 | **T2m ∥ T10a** | T1（T2m 还要 T4） | 网格/元数据/`export_snapshot` ∥ crate 内 feature gate |
| 2c | **T4.5** | T3,T4 | 把 T3 的临时取边逻辑换成 T4 的真选择器 |
| 3 | **T5** | T2,T3,T4,T2m,T4.5 | `AutoKernel`：句柄命名空间 + 20 行路由矩阵 + 单向桥 + fallback 记录 |
| 3.5 | **T10b1** | T5 | feature 声明与四级传播 + `AutoKernel` 的 `#[cfg]` 门 |
| 4 | **T5.5 ∥ T6** | T5,T10b1 | 内核接管（mcp/app 的 8 个 `active_solid` 消费点）∥ 导出往返门（1e-9） |
| 5 | **T6.5 ∥ T10b2** | T5.5,T6 / T10b1,T5.5 | 断言归属表 + OCCT 能力评估 ∥ 纯解析构建 + CI |
| 6 | **T11** | 全部 | 全量门禁（两套）+ 报告（Lead 亲做） |

**关键路径**：T1 → T3 → T4.5 → T5 → T10b1 → T5.5 → T6.5 → T11。

**并行注意**：T2/T3/T4 写不同文件可以并起；T2m 要等 T4（做 id 交叉断言）；T10a 只动 `crates/aether-kernel-occt` 的 `Cargo.toml`/`lib.rs`，放批 2。

---

## 7. 预置提示词（可直接复制粘贴）

> **用法**：把每个代码块**整段**作为 `subagent` 的 `prompt` 发出去。所有提示词都自带环境前缀与纪律，不需要你再补充。
> **命名建议**：`t1-impl`、`t2-impl`、…、`t4b-review`。

### 7.1 T1 提示词

```text
你是 AETHER-CAD Phase 15A 的 T1 实现者。工作目录 G:\newcad，分支 task/t1（worktree .worktrees/t1）。

【必读，按序】
1. G:\newcad\docs\PHASE15_HANDOVER.md 的 §2（硬约束）、§5.1（生命周期）
2. G:\newcad\docs\evidence\T15.0b_contract.md 全文（契约 D1–D16，不可改）
3. G:\newcad\docs\superpowers\plans\2026-12-03-phase15a-occt-kernel.md 的 `## T1 brief` 一节（逐字照做）
4. G:\newcad\docs\evidence\plan_review\CADRUM_API_SURVEY.md 的 §1（API 清单）、§2.6（id 语义）、§2.9（元数据）

【你的写域（只许改这些）】
crates/aether-kernel-occt/**（新建）、crates/aether-contracts/src/lib.rs、
crates/aether-kernel/src/{tessellator,lib}.rs、根 Cargo.toml、docs/evidence/T1.log

【环境前缀（每个 bash 调用都要）】
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP='G:\newcad\target\tmp'
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target
cargo 一律 -j 1（clippy 可 -j 2）。

【必须交付】
1. `crates/aether-kernel-occt` crate，8 个模块（primitives/topology/boolean/io/features/selector/mesh/metrics）全部在 lib.rs 挂上，stub 委派。
2. `OcctKernel { solids: Mutex<HashMap<u64, cadrum::Solid>>, next_id: AtomicU64 }`，实现 `Send + Sync`。
3. 本任务**真正实现**：create_box、create_cylinder、solid_metrics（volume/area/centroid/bbox/inertia/is_watertight 全部有值）、mirror_solid、translate_solid。
   其余方法返回 Err("T<NN>: not implemented yet")。
4. `GeometryKernelTrait` 追加 6 个默认带 Err 的方法：solid_metrics / solid_mesh / face_metadata / edge_metadata / write_step / read_step；
   并新增契约结构 `SolidMetricsContract`，其中 `inertia_world_origin_unit_density: Option<[[f64;3];3]>`（解析后端必须 None，不许全零矩阵）。
5. 解析内核（tessellator.rs）实现这 6 个方法；`read_step` 加防线：解析结果 volume<=0 或 faces 为空 → Err。
6. `topology.rs` 提供：FaceIndex/EdgeIndex（u64→u32，1 基，按遍历序，**不得截断**）+ `longest_top_edge_id(&Solid) -> Option<u64>`（临时给 T3 用，T4.5 会删）。
7. 测试：tests/send_sync.rs（2 个）+ tests/primitives.rs（3 个，体积精确到 1e-12，bbox 容差 1e-5）。
8. docs/evidence/T1.log：冷构建耗时与配方、6 个新方法清单、id 映射规则、并发测试结果、既有 178 是否仍全绿。

【TDD】先写失败测试 → 跑它贴真实失败输出 → 实现 → 跑通。
【门禁（必须自己跑并贴输出）】
cargo fmt --all -- --check
cargo clippy -j 2 -p aether-kernel-occt -p aether-contracts -p aether-kernel --all-targets -- -D warnings
cargo test -j 1 -p aether-kernel-occt
cargo test -j 1 --workspace          # 既有 178 必须仍全绿
【提交】只 add 自己写域内的文件，conventional message：
feat(kernel-occt): Mutex handle table, primitives, trait extension, module skeleton

【汇报格式】冷构建耗时/配方 · 6 个新方法签名 · id 映射一句话 · 并发测试结果 · 178 是否全绿 · 与契约不符的实测（如有）
【禁止】改其他 crate、放宽断言、`git add -A`、未经允许改契约、启用 cadrum 的 source feature。
```

### 7.2 T2 提示词

```text
你是 AETHER-CAD Phase 15A 的 T2 实现者（OCCT 布尔 + STEP IO + 水密边界）。分支 task/t2（worktree .worktrees/t2）。

【必读】PHASE15_HANDOVER.md §2/§5.1；契约 D3（布尔）/D6（水密）/D9（桥单向）/D12（Error 断言纪律）；
计划 `## T2 brief`；CADRUM_API_SURVEY.md §2.7（布尔健壮性）、§2.10（序列化）、§2.1（水密）。

【写域】crates/aether-kernel-occt/src/{boolean,io}.rs、tests/{boolean_step,watertight}.rs、docs/evidence/T2.log

【环境前缀】同 T1（PATH / TMP / TEMP / OCCT_ROOT / CARGO_TARGET_DIR，cargo -j 1）。

【核心事实（必须按这个写，不是猜的）】
- 一律 `Solid::boolean(...).build_vec()`，**不用 build()**：不相交并集 build() = Err NotOne(n)，
  build_vec() = Ok len=n；len==1 正常，len==0 → Err("boolean produced no solid …")，
  len>1 → Err("boolean produced {n} disjoint solids …")。**不许取第一个。**
- 重复实体：OcctKernel 只兜底 Err("duplicate solids …")（含 cadrum 原文），真正的去重在 AutoKernel（T5）。
- subtract 完全吃掉 = Err NotOne(0)，不是"体积 0 的成功"。
- read_step：cadrum 读不到实体返回 Ok(vec![]) → **必须拒绝空 Vec 与 len>1**。
- is_watertight 本体已在 T1 的 solid_metrics 里；本任务只写边界测试：闭合盒 true、开顶抽壳件 true、
  封闭双壳抽壳件 **false（假阴性，文档要写明）**。

【测试（先失败后通过）】
- subtract_gives_700 / intersect_gives_300 / union_gives_1700（两 10mm 立方体、b 沿 +x 平移 7mm；1e-9 相对）
- disjoint_union_is_reported_not_silently_truncated（错误文本含 "disjoint" 与 "2"）
- duplicate_solid_union_is_an_error_not_a_panic
- subtract_that_consumes_everything_is_an_error（含 "no solid"）
- step_roundtrip_preserves_volume（<1e-12；STEP 文本含 MANIFOLD_SOLID_BREP、不含 FACETED_BREP）
- externally_tangent_tool_leaves_volume_exactly（基体 100×80×50，圆柱 r=10 h=60 center=[110,40,-5] 轴 +Z → 体积仍 400000，1e-9）
  ★ 注意：x=110 才是真外切；x=100 会嵌入 10mm。

【门禁】fmt、clippy(-p aether-kernel-occt)、`cargo test -j 1 -p aether-kernel-occt`、`cargo test -j 1 --workspace`（178 全绿）
【提交】feat(kernel-occt): robust boolean via build_vec, STEP roundtrip, watertight proxy
【汇报】每个测试的实测数值 + NotOne 行为表 + 178 是否全绿。
```

### 7.3 T3 提示词

```text
你是 AETHER-CAD Phase 15A 的 T3 实现者（圆角/倒角/抽壳 + 惯量对照测试）。分支 task/t3（worktree .worktrees/t3）。

【必读】PHASE15_HANDOVER.md §2/§5.1；契约 D1（句柄表）/D4（shell）/D5（inertia）/D12（容差）/D15（自愈）；
计划 `## T3 brief`；CADRUM_API_SURVEY.md §0 坑一（shell 语义）、§2.3（圆角）、§1.2（fillet/shell/inertia 签名）。

【写域】crates/aether-kernel-occt/src/features.rs、tests/fatal_defects.rs、docs/evidence/T3.log

【环境前缀】同 T1（cargo -j 1）。

【实现要点】
- apply_fillet：在同一把锁、同一 Solid 实例内取边 → fillet_edges(r, edges) → (handle, None)；Err(Fillet) 原样透传。
  ★ Edge 不能 clone 出借用作用域（clone 出来是 foreign edge，fillet 会报 "MakeFillet did not complete"），
    必须把 iter_edge() 的引用直接喂给 fillet_edges。
  ★ 临时取边（勘误 #2，WP-S13 已落正文）：**不许用** T1 的 `topology::longest_top_edge_id`——它取的是**全局最长边**（100×80×50 盒上是 100 mm 的边，切除 772.5666），而验收值 618.0532894154 对应的是 **L=80** 的边，两者数学不相容。T3 期间改用**确定性几何规则**取边（顶面 `x=min_x` 的 80 mm 边），并用 `// TEMP-SELECTOR:` 注释标出（T4.5 换真选择器；T4.5 已删掉该临时函数）。
- apply_chamfer：必须真的实现（trait 默认实现是静默 Ok(base_handle)）；chamfer_edges。
- apply_shell：传 -thickness.abs()；成功后做不变量：体积相对变化 <1e-6 → Err("shell changed nothing")；
  bbox 与输入一致（容差 1e-5，OCCT 的 bounding_box 带公差，不许写"完全相等"）。
- 三个方法都必须拒绝空选择器：Err，不得 Ok(base)。
- 不要实现 solid_metrics（归 T1）；惯量只写测试。

【7 个测试（先失败后通过）】
1. fillet_is_a_true_arc：100×80×50 盒、选一条 80mm 边、r=6 → 体积 = 400000 − 618.0532894154（1e-6 相对）。
   selector 写法示例（勘误 #3，WP-S13 已落正文）：And(EdgeParallel{axis:[0,1,0]}, WithinSphere{center:[0,40,50], radius:10.0})，
   并断言 query_selector 选中边数 == 1。（axis [0,0,1] 选到的是 50mm 竖边，错）
   ★ 原示例 `center:[50,40,50], radius:60.0` 是错的：`WithinSphere` 对边用**中点距离**，两条顶面 Y 向边中点
     `(0,40,50)`/`(100,40,50)` 到 `[50,40,50]` 都是 50 ≤ 60 → 会选中 **2 条**（T4 实测；改后 1 条）。
2. fillet_r49_succeeds_and_r60_errors：100×100×50 板顶面边，r=49 Ok、r=60 Err 且 to_string() 含 "Fillet"。
3. shell_is_inward_and_matches_the_analytic_volume：100×80×50 开顶盒、t=2 → bbox 不变 + 体积 49792.0（1e-9）。
4. shell_collapse_is_an_error_not_a_success：封闭盒 t=-30 → Err(Shell)。
   ★ t=-2 在封闭盒上是 Ok（体积 64384），不许写成"封闭盒必 Err"。
5. shell_that_changes_nothing_is_rejected：开顶盒 t=-40 → OCCT 返回 Ok 且体积不变 → 必须 Err（含 "changed nothing"）。
6. inertia_is_about_world_origin_at_unit_density（对照测试）：
   原点盒 Ixx=1.1866666667e9 / Iyy=1.6666666667e9 / Izz=2.1866666667e9（1e-9）；
   平移 +1000 x 后 Iyy=4.4166666667e11（平行轴）。只测原点盒子会误通过。
7. empty_selector_is_an_error_not_a_silent_success。

【门禁】fmt、clippy、`cargo test -j 1 -p aether-kernel-occt`、`cargo test -j 1 --workspace`（178 全绿）
【提交】feat(kernel-occt): true-arc fillet, chamfer, inward shell with no-op invariant
【汇报】7 个测试的实测数字 + 临时 selector 的位置（行号）+ 178 是否全绿。
```

### 7.4 T4 提示词

```text
你是 AETHER-CAD Phase 15A 的 T4 实现者（OCCT 语义选择器）。分支 task/t4（worktree .worktrees/t4）。

【必读】PHASE15_HANDOVER.md §2/§5.1；契约 D7（12 变体 / 实现 11 个 / id 语义 / Face 无法向）；
计划 `## T4 brief`；CADRUM_API_SURVEY.md §3（选择器映射表与配方）；
crates/aether-contracts/src/lib.rs 的 SemanticPredicateContract（自己数一遍变体）。

【写域】crates/aether-kernel-occt/src/selector.rs、tests/selector.rs、docs/evidence/T4.log

【环境前缀】同 T1（cargo -j 1）。

【实现要点】
- 用 T1 的 topology::FaceIndex/EdgeIndex 做 u64→u32（1 基、遍历序、不得截断）。
- 可实现 11 个谓词；`FromFeature` 显式 Err，错误文本同时含 "FromFeature" 与 "not supported"。
- TopologyDomain::Vertices → Err（cadrum 没有 TopoDS_Vertex 导出）。
- NormalParallel 只对 SurfaceKind::Plane 保证正确；曲面返 Err（不是 false）。
- EdgeParallel 对圆弧边返 Err（不是 false）。
- EdgeConvexity：二选一并写进 T4.log —— (a) 显式 Err；(b) 反查邻面 + contains 探针推导（配方见 survey §3.3），
  非恰好两面相邻的边返 Err。**不许返回空集合冒充"没选中"**。
- 额外交付（T4.5 依赖）：`pub fn resolve_edges(solid:&Solid, sel:&SemanticSelectorContract) -> Result<Vec<u64>,String>`
  （求值成可直接喂 fillet_edges 的 Edge::id() 列表；空集必须 Err）。

【测试（先失败后通过）】
- 12 个变体逐个覆盖：11 个可实现各 1 正例 + 1 反例；FromFeature Err；Vertices Err；
  NormalParallel 曲面 Err；EdgeParallel 圆边 Err。
- id 稳定性：同一 handle 连续两次 query_selector 返回完全相同的 Vec<u32>。
- 不要写 face_metadata 交叉断言（归 T2m）。

【门禁】fmt、clippy、`cargo test -j 1 -p aether-kernel-occt`、`cargo test -j 1 --workspace`
【提交】feat(kernel-occt): semantic selector over OCCT topology (11 predicates)
【汇报】每个谓词 → 哪个 OCCT 属性 / 哪些返 Err / 理由；EdgeConvexity 选了哪条路；resolve_edges 签名。
```

### 7.5 T2m 提示词

```text
你是 AETHER-CAD Phase 15A 的 T2m 实现者（网格/元数据/export_snapshot）。分支 task/t2m（worktree .worktrees/t2m）。

【必读】PHASE15_HANDOVER.md §2/§5.1；契约 D9.1（Mesh→契约映射）、D9.2（占位字段）、D7.3（id 映射）；
计划 `## T2m brief`；CADRUM_API_SURVEY.md §2.8（网格）、§2.9（面/边元数据）。

【写域】crates/aether-kernel-occt/src/{mesh.rs, metrics.rs 的元数据辅助部分}、tests/mesh_metadata.rs、docs/evidence/T2m.log

【环境前缀】同 T1（cargo -j 1）。

【实现要点】
- Mesh → TessellatedSolidContract：positions/normals/edge_polylines 是 Vec<f32>（f64 降精度）；
  indices 是 usize→u32；triangle_face_ids 是 Vec<u64>→u32 **必须走 T1 的稠密映射，不许截断**；
  dist_to_intersection **cadrum 无对应 → 填 0 并在注释写明是占位**。
- 面/边元数据按契约 D9.2：provenance_feature=""、is_inner_cavity=false、normal 用 Face::project(Face::center()).1、
  face bbox 从 Mesh 按 face_id 聚合、edge length 用 approximation_segments 折线长、dihedral/convexity 自行推导。
- 提供 `occt_default_tessellation()`（deflection_angular=0.2 rad；cadrum 默认 0.5 rad=28.6° 太粗）。
- export_snapshot 的 OCCT 实现：main_solid_mesh / faces / edges / volume_after 全部填对；
  volume_before 由调用方（AutoKernel）给。
- **不要实现 solid_metrics 本体**（归 T1）。

【5 个测试（先失败后通过）】
1. mesh_maps_to_the_contract_with_default_tessellation：fillet r6 体、Tessellation::default() →
   vertices 62 / indices 144 / face_ids 48（R4_bridge.log 实测），字段长度与类型断言。
2. tighter_angular_deflection_adds_vertices：0.2 rad → 顶点数 > 62、无 NaN、triangle_face_ids.len()==indices/3
   （不要断言具体顶点数）。
3. mesh_is_deterministic_on_the_same_solid：同一 handle 两次 solid_mesh 逐元素相同。
4. face_and_edge_metadata_are_populated：盒 6 面 12 边；face.area 之和 ≈34000（1e-6）；
   face_metadata 的 face_id 集合 == query_selector(全部面) 的集合（同一映射）。
5. export_snapshot_works_for_an_occt_solid：mesh 非空、faces.len()==6、volume_after==400000、两个占位字段显式。

【门禁】fmt、clippy、`cargo test -j 1 -p aether-kernel-occt`、`cargo test -j 1 --workspace`
【提交】feat(kernel-occt): mesh and metadata channel for OCCT solids
【汇报】映射表逐字段结论 + 占位字段清单 + 178 是否全绿。
```

### 7.6 T10a 提示词

```text
你是 AETHER-CAD Phase 15A 的 T10a 实现者（crate 内 feature gate）。分支 task/t10a（worktree .worktrees/t10a）。

【必读】PHASE15_HANDOVER.md §2；契约 D13（禁用 source feature）、D14（默认关闭）；
计划 `## T10a brief`。

【写域】crates/aether-kernel-occt/{Cargo.toml, src/lib.rs}、docs/evidence/T10a.log

【环境前缀】同 T1（cargo -j 1）。

【要做】
- cadrum 设为 optional；[features] default=["occt"]、occt=["dep:cadrum"]。
- lib.rs：occt 开启时才挂 8 个模块；关闭时提供双形态空壳（OcctKernel 存在但所有方法 Err
  "built without occt feature"），保证 crate 仍能编译、类型仍可用。
  ★ 注意空壳不能含 cadrum::Solid 字段，否则关 feature 编不过（要两个 struct 定义或 PhantomData）。

【验收（自己跑并贴输出）】
cargo build -j 1 -p aether-kernel-occt --no-default-features
test "$(cargo tree -p aether-kernel-occt --no-default-features | grep -c cadrum || true)" -eq 0
  ★ grep -c 计数为 0 时退出码是 1，必须写 `|| true`，否则假失败。
cargo test -j 1 -p aether-kernel-occt       # 默认 feature 下全绿

【提交】feat(kernel-occt): make cadrum optional behind the occt feature
【汇报】两种构建的产物大小与耗时 + grep 结果 + 178 是否全绿。
```

### 7.7 T4.5 提示词

```text
你是 AETHER-CAD Phase 15A 的 T4.5 实现者。你的唯一职责：**把 T3 留下的临时取边逻辑换成 T4 的真选择器**。
分支 task/t4b（worktree .worktrees/t4b）。

【必读】PHASE15_HANDOVER.md §2；契约 D7.3；计划 `## T4.5 brief`；
crates/aether-kernel-occt/src/features.rs 里所有 `// TEMP-SELECTOR:` 注释。

【写域】crates/aether-kernel-occt/src/{features.rs, topology.rs}（删掉 longest_top_edge_id）、
tests/fatal_defects.rs、docs/evidence/T4.5.log

【环境前缀】同 T1（cargo -j 1）。

【为什么必须做】T3 与 T4 并行时，T3 先用"取最长边"的假逻辑让测试绿。T4 合并后没有任何任务会再打开
features.rs —— 不替换的话，apply_fillet 在生产路径上会**忽略用户传入的任何 selector**，比折面圆角更糟。

【TDD】
1. 先写失败测试 the_same_base_with_two_selectors_picks_different_edges：
   100×80×50 盒，selector A 选中顶面 4 条边 r=2 → V_A；selector B 只选 1 条 80mm 边 r=2 → V_B；
   断言 V_A > 2.0 * V_B。用当前临时逻辑跑 → 必须失败。
   ★ 这里测的是 OcctKernel（没有 fallbacks()），不要断言 fallback 记录。
2. 把 features.rs 里的临时段落改成调 selector::resolve_edges(&solid, selector)。
3. 删掉 topology::longest_top_edge_id。

【出口判据（写进 T4.5.log）】
- `grep -n "TEMP-SELECTOR\|longest_top_edge_id\|FIXME" crates/aether-kernel-occt/src/` **无输出**
- 上面那条测试通过；T3 的 7 个测试仍全绿
- cargo test -j 1 -p aether-kernel-occt 全绿；cargo test -j 1 --workspace 178 全绿

【提交】refactor(kernel-occt): replace the temporary edge picker with the real selector
【汇报】grep 输出（空）+ 新测试的 V_A/V_B 实测值 + 178 是否全绿。
```

### 7.8 T5 提示词

```text
你是 AETHER-CAD Phase 15A 的 T5 实现者（AutoKernel：命名空间 + 路由 + 桥 + fallback）。
分支 task/t5（worktree .worktrees/t5）。这是本阶段最难的一个任务。

【必读】PHASE15_HANDOVER.md §2/§5.1；契约 **D16 全文（20 行路由矩阵 + R1/R2/R3 三条总则）**、
D2（FallbackRecord）、D9（桥单向）、D10（句柄命名空间）、D3.3（重复实体两层分工）、D15（自愈）、D8（draft）；
计划 `## T5 brief`；PLAN_REVIEW_2.md 的 S3（为什么必须有命名空间）。

【写域】crates/aether-kernel/src/{auto_kernel.rs, lib.rs}、crates/aether-kernel/Cargo.toml、
crates/aether-kernel/tests/auto_kernel.rs（首行 `#![cfg(feature = "occt")]`）、docs/evidence/T5.log

【环境前缀】同 T1（cargo -j 1）。

【实现要点】
1. 结构：
   AutoKernel { analytic: HybridGeometryKernel, occt: OcctKernel,
                handles: Mutex<HashMap<u64, BackendRef>>, next_id: AtomicU64,
                fallbacks: Mutex<Vec<FallbackRecord>> }
   BackendRef{Analytic(u64)|Occt(u64)}、BackendKind{Analytic|Occt}、
   FallbackReason{Unsupported|BackendError(String)|DegradedResult(String)}（定义一次）。
2. **句柄命名空间（D10）**：AutoKernel 是唯一分配者，对 trait 永远返回自己的 id。
   必须有负向测试证明两后端 handle 不冲突。
3. **按 D16 的 20 行矩阵逐行实现**，不许写成"先试解析"：
   - 解析-first：create_box/create_cylinder/boolean_op（OCCT-first 之外的）
   - OCCT-first：apply_fillet / apply_shell（apply_chamfer 无解析回退）
   - 仅解析：extrude_polygon（含 draft）、revolve/sweep/loft
   - 跟随 handle：mirror/translate/query_selector/export_snapshot/solid_metrics/solid_mesh/
     face_metadata/edge_metadata/write_step
   - read_step：先解析，结果必须 volume>0 且 faces 非空才算成功，否则回落 OCCT；两者都失败才 Err
   - R1：任一操作数是 OCCT 句柄 → 该操作必须全在 OCCT 完成
   - R2：只有全解析操作数才允许 OCCT→解析回退；OCCT 句柄上的失败直接 Err
   - R3：每次操作级跨后端都记一条 FallbackRecord
4. 桥：解析体 → write_step → **self.occt.read_step(bytes)** → OCCT handle。
   ★ 不许直接调 cadrum::read_step —— aether-kernel 不直接依赖 cadrum，所有 OCCT 调用关在 aether-kernel-occt 里。
5. AutoKernel 去重：调 OCCT 前做 bbox+volume 相等的去重，union(a,a) 正常返回 base 几何、不报错。

【9 个测试（先失败后通过）】
1. clean_box_goes_through_the_analytic_path_without_fallback（体积 400000，1e-12；fallbacks() 空）
2. fillet_goes_to_occt_first（100×80×50、80mm 边、r=6 → 400000−618.0532894154，1e-6；fallbacks() 空）
   ★ 这条是 v1 计划缺失的那条；没有它，"交付后仍是折面圆角"不会被发现。
3. fillet_falls_back_to_analytic_self_healing_when_occt_errors（100×100×50、r=60 →
   OCCT Err → 解析 Ok + Some(warning)，fallback_value_mm ≈48；fallbacks() 恰好 1 条 BackendError；
   ★ ≈48 是代码推算值，必须在 T5.log 记录实测；偏差 >5% 回来报告改契约 D15.3）
4. mixed_handles_route_by_ownership（box→fillet→boolean 走 OCCT，体积正确）
5. chamfer_does_not_fall_back_to_silent_clamping（100×100×50 倒角 60mm → 必须 Err，不许回退解析）
6. duplicate_union_returns_the_base_and_records_nothing
7. the_bridge_preserves_volume_within_1e_9
8. handles_never_collide_across_backends
9. read_step_returns_the_backend_that_actually_parsed_it（OCCT 写出的 STEP → 必须回落到 OCCT）

【门禁】fmt、clippy(-p aether-kernel -p aether-kernel-occt)、
cargo test -j 1 -p aether-kernel --features occt、cargo test -j 1 --workspace（178 全绿）
【提交】feat(kernel): AutoKernel with ownership-based routing, one-way bridge, fallback records
【汇报】20 行矩阵逐行实现方式 + 桥实测误差 + 9 个测试的实测数字 + ≈48 的实测值 + 178 是否全绿。
```

### 7.9 T10b1 提示词

```text
你是 AETHER-CAD Phase 15A 的 T10b1 实现者（feature 声明与四级传播）。分支 task/t10b1（worktree .worktrees/t10b1）。

【必读】PHASE15_HANDOVER.md §2；契约 D14（默认关闭）；计划 `## T10b1 brief`；
PLAN_REVIEW_2.md S6（为什么只关自己的 default features 不够）。

【写域】crates/{aether-kernel,aether-app,aether-lang,aether-mcp}/Cargo.toml、
crates/aether-kernel/src/{lib.rs, auto_kernel.rs}、crates/aether-kernel/tests/auto_kernel.rs、
根 Cargo.toml、docs/evidence/T10b1.log

【环境前缀】同 T1（cargo -j 1）。

【要做】
1. aether-kernel/Cargo.toml：aether-kernel-occt = { path=…, optional=true }，
   [features] occt=["dep:aether-kernel-occt"]（不进 default）。
2. auto_kernel.rs / lib.rs：整个 AutoKernel 用 #[cfg(feature="occt")] 门住；关闭时产品路径与今天完全一致。
3. 四级传播：aether-app 的 occt = ["aether-kernel/occt","aether-mcp/occt","aether-lang/occt"]，
   每级依赖写 default-features=false + features=["occt"]。
4. 关键：T5 无条件加了 aether-kernel → aether-kernel-occt 依赖，本任务必须把它改成 optional，
   否则从波次 3 之后默认构建就会拉 OCCT，违反 D14。

【验收（自己跑并贴输出）】
cargo build -j 1 -p aether-kernel --no-default-features
test "$(cargo tree -p aether-kernel --no-default-features | grep -c cadrum || true)" -eq 0
cargo build -j 1 -p aether-app --features occt
cargo test -j 1 --workspace            # 既有 178 全绿

【提交】build: gate the OCCT backend behind an opt-in feature across the workspace
【汇报】两种构建的产物差异 + cargo tree 结果 + 178 是否全绿。
```

### 7.10 T5.5 提示词

```text
你是 AETHER-CAD Phase 15A 的 T5.5 实现者（内核接管）。分支 task/t55（worktree .worktrees/t55）。
这是"让 Phase 15A 真的生效"的任务——不做它，前面所有工作都没人调用。

【必读】PHASE15_HANDOVER.md §2/§5.1；契约 D9（OCCT 体无 BRepSolid）、D14（默认关闭）、D16 #15–#19；
计划 `## T5.5 brief`；PLAN_REVIEW_2.md 的 S1（为什么必须有接管点）。

【写域】crates/aether-mcp/src/tools.rs、crates/aether-mcp/Cargo.toml、
crates/aether-app/src/{server.rs, main.rs, lib.rs}、crates/aether-app/tests/occt_mcp_smoke.rs
（首行 `#![cfg(feature="occt")]`）、docs/evidence/T5.5.log

【环境前缀】同 T1（cargo -j 1）。

【Step 1：先摸清 8 个消费点】
crates/aether-mcp/src/tools.rs:300-303 的 active_solid(state) -> Option<Arc<StoredSolidState>>
被 :561/:686/:760/:869/:1113/:1211/:1258/:1483 八处使用。逐处记录"它到底要 BRepSolid 的什么"
（名称/mesh/面边/体积/STEP 字节/剖面/曲面分析），写进 T5.5.log 的 8 行表：
行号 | 需要什么 | OCCT 能不能做 | 实现方式。

【Step 2：替换】
- McpWorkspaceState.kernel 改为 AutoKernel（#[cfg(feature="occt")] 时；否则保持 HybridGeometryKernel）。
- 用窄接口取代 active_solid：
  struct SolidView { name, metrics: SolidMetricsContract, mesh: TessellatedSolidContract,
                     faces: Vec<FaceMetadataContract>, edges: Vec<EdgeMetadataContract>, step: Vec<u8> }
  fn active_view(state) -> Option<Result<SolidView, String>>   ← 全部从 trait 的 6 个新方法取
- 解析专属能力（surfaces.rs 的 SSI 曲面分析、section.rs 的精确剖面）在 OCCT 句柄上：
  要么 Err("… requires the analytic backend")，要么用 half_space 布尔实现。逐点决策并记录，**不许静默返回空**。

【测试】
- 默认（无 feature）：既有 178 全绿，aether-mcp 行为不变。
- --features occt：occt_mcp_smoke.rs 走 /api/evaluate → /api/snapshot/1/binary → /api/export/stp 全链路，
  断言 STEP 含 MANIFOLD_SOLID_BREP、mesh 非空。

【门禁】fmt、clippy、`cargo test -j 1 --workspace`（178）、
`cargo test -j 1 -p aether-app -p aether-mcp --features occt`
【提交】feat(mcp): route the workspace kernel through AutoKernel behind the occt feature
【汇报】8 行消费点表 + 逐点实现方式 + 两套测试结果。
```

### 7.11 T6 提示词

```text
你是 AETHER-CAD Phase 15A 的 T6 实现者（导出往返门）。分支 task/t6（worktree .worktrees/t6）。
这是本项目最重要的新门禁——它要永久防住"导出的东西和内存里的东西不是同一个零件"。

【必读】PHASE15_HANDOVER.md §2；契约 D6.2（门禁定义）；计划 `## T6 brief`。

【写域】crates/aether-app/tests/export_roundtrip_gate.rs（首行 `#![cfg(feature="occt")]`）、
crates/aether-app/tests/fixtures/faceted_whitelist.json（内容必须 `{"entries": []}`）、docs/evidence/T6.log

【环境前缀】同 T1（cargo -j 1）。

【3 个测试（先失败后通过）】
1. every_feature_combination_roundtrips_within_1e_9
   —— 6 个组合：box / box-bore / box-shell / box-fillet / box-chamfer / box-shell-fillet
   每个：build → solid_metrics.volume → write_step → read_step → solid_metrics.volume
   相对差 < **1e-9**（不是 1e-6）；STEP 文本含 MANIFOLD_SOLID_BREP 或 BREP_WITH_VOIDS，且不含 FACETED_BREP。
2. the_gate_would_have_caught_the_un_shelled_export
   —— 负向对照：把抽壳件的 STEP 换成抽壳前父体的 STEP，断言门禁会发现（相对差 > 1e-9）。
3. a_faceted_export_is_rejected_unless_whitelisted
   —— 白名单本阶段必须为空清单；出现 FACETED_BREP 即失败。

【门禁】cargo test -j 1 -p aether-app --features occt --test export_roundtrip_gate
        cargo test -j 1 --workspace（178 全绿）
【提交】test(app): export roundtrip gate with a negative control
【汇报】6 个组合的实测相对差 + 负向对照的实测差值 + 门禁具体能抓住哪类缺陷。
```

### 7.12 T6.5 提示词

```text
你是 AETHER-CAD Phase 15A 的 T6.5 实现者（断言归属 + OCCT 能力评估）。分支 task/t65（worktree .worktrees/t65）。

【必读】PHASE15_HANDOVER.md §2；契约 D14.4；计划 `## T6.5 brief`（含 7 行复现表）；
PLAN_REVIEW_2.md §5（既有测试冲突表）。

【写域】crates/aether-app/tests/occt_capability_eval.rs（新建，首行 `#![cfg(feature="occt")]`）、
crates/aether-app/tests/ 里既有文件的**注释**、docs/evidence/T6.5.log、
docs/evidence/T6.5_assertion_ownership.md

【环境前缀】同 T1（cargo -j 1）。

【任务】
1. 写 docs/evidence/T6.5_assertion_ownership.md：逐文件写"跑哪个后端 / 为什么 / 将来换后端怎么改"。
   关键结论：
   - capability_boundary_eval.rs **保持跑解析内核**（白盒：17 处 get_solid、exact_brep 面数断言），
     文件头加注释"这是 fast-path 边界，不是产品内核"。
   - shell_export_honesty.rs 保持（P0-1 回归，解析后端）。
   - catia_volume_regression.rs / spec_parameterization_eval.rs / fixtures 本阶段不动。
2. 新建 occt_capability_eval.rs，按计划 T6.5 的 **7 行表**逐条断言"已修复"：
   抽壳导出 / 圆角折面 / 凹圆角 no-op / 抽壳 no-op / 不相交布尔 / 无惯量 / 水密假阴性。
   每行都要有负向对照（表里已写明）。T6.5.log 里写实际条数 N（不要声称"审计的 6 步"——代码里没有这个清单）。

【门禁】cargo test -j 1 --workspace（178 全绿）；cargo test -j 1 -p aether-app --features occt
【提交】test(app): assertion ownership map and OCCT capability evaluation
【汇报】N 条复现步骤各自实测值 + 归属表要点 + 两套测试结果。
```

### 7.13 T10b2 提示词

```text
你是 AETHER-CAD Phase 15A 的 T10b2 实现者（纯解析构建 + CI）。分支 task/t10b2（worktree .worktrees/t10b2）。

【必读】PHASE15_HANDOVER.md §2；契约 D13.2（CI 的 OCCT 获取）；计划 `## T10b2 brief`；
.github/workflows/ci.yml 现状（已有 Swatinem/rust-cache，不要重复加）。

【写域】.github/workflows/ci.yml、docs/evidence/T10b2.log

【环境前缀】同 T1（cargo -j 1）。

【要做】
1. 本机验收（不是只在 CI 跑）：
   cargo build -j 1 -p aether-app --no-default-features
   test "$(cargo tree -p aether-app --no-default-features | grep -c cadrum || true)" -eq 0
   cargo build -j 1 -p aether-app --features occt
2. ci.yml 的 rust job：
   - 增加 OCCT_ROOT 获取步骤：优先 actions/cache 缓存解压后目录（473 MB）；
     不命中时下载 37 MiB 压缩包（URL: https://github.com/lzpel/cadrum/releases/download/occt-8_0_1_rev4/
     occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD.tar.xz；Linux 用对应 asset）或通过 CADRUM_PREBUILT_URL。
   - timeout-minutes: 90；cadrum 版本 pin 校验。
   - **不要**再重复加 Swatinem/rust-cache（ci.yml:23 已有）。
3. 增加一个 --features occt 的测试 job；默认 job 保持既有 178 全绿。
   ★ github runner 是 ubuntu：cadrum 的 Linux 预编译资产存在，但**未实跑验证**——如果无法验证，
     在 T10b2.log 里明确写"CI 未实跑，只做了本机等价验证"。

【提交】ci: build and test the OCCT backend behind a cached prebuilt asset
【汇报】三条本机验收命令的输出 + ci.yml 的 diff 摘要 + 哪些是未验证的。
```

### 7.14 T11 提示词（Lead 自己做，不派发）

T11 由你（Lead）亲自执行，不要派给 subagent：

```bash
cd /g/newcad
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP='G:\newcad\target\tmp'
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target

cargo fmt --all -- --check
cargo clippy -j 2 --workspace --all-targets -- -D warnings
cargo test -j 1 --workspace                                    # 既有 178 全绿（按测试名核对，不按总数）
cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt

# 82 件重建不要求变（世界 2 未迁移）：三总装仍 exit 0，FACETED 仍 7/82
cargo run -j 1 -p aether-app -- --build-chassis exports/t11_chassis
cargo run -j 1 -p aether-app -- --build-turbofan exports/t11_turbofan
cargo run -j 1 -p aether-app -- --build-porsche911 exports/t11_porsche911
```

然后写 `docs/evidence/T11.log`（全量门禁输出 + 82 件计数）并更新 `AETHER_CAD_PHASE9_14_REPORT.md` 之后的状态。

### 7.15 审查者提示词（每个任务都要派一个全新 subagent）

> 把 `<N>` 换成任务号，`<ID>` 换成 commit 短哈希。**必须是没参与该任务实现的 agent。**

```text
你是 AETHER-CAD Phase 15A 任务 T<N> 的独立审查者。你没有参与这个任务的实现。
仓库 G:\newcad，被审提交 <ID>（`git show <ID>`），当前在分支 task/t<N> 或已合并到 master。

【必读】G:\newcad\docs\PHASE15_HANDOVER.md §2（纪律）、
G:\newcad\docs\evidence\T15.0b_contract.md 里与本任务有关的决策、
G:\newcad\docs\superpowers\plans\2026-12-03-phase15a-occt-kernel.md 的 `## T<N> brief`。

【环境前缀】
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP='G:\newcad\target\tmp'
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target
cargo -j 1。

【你必须做的事】
1. `git show --stat <ID>`：确认只改了 brief 声明的写域；越界即 CHANGES_REQUIRED。
2. **独立复现** brief 里声明的主门禁命令（自己跑，不看实现者的贴图），核对通过数。
3. 逐条检查：
   - 有没有断言被放宽/删除？有没有 `#[ignore]`？有没有硬编码"刚好通过"的值？
   - 有没有"OCCT 返回 Ok 就当作对"的盲区？每个 Ok 是否还有独立的量值不变量？
   - 负向对照测试是否真的会在"修好之前"失败（把实现临时改回去跑一次，或读代码论证）？
   - 有没有静默降级（空集合当没选中、no-op 当成功、Err 被吞）？
4. 检查测试数字是否与 brief 要求一致（例如 618.0532894154 / 49792.0 / 400000 / 1e-9 等）。

【输出】只写 `docs/evidence/plan_review/T<N>_REVIEW.md`：
## 结论：PASS / CHANGES_REQUIRED
## 复现结果（命令 + 真实输出片段）
## 问题清单（若 CHANGES_REQUIRED：文件:行号 + 问题 + 建议改法）
## 我无法判断的

最后用一段话给 Lead：PASS 还是 CHANGES_REQUIRED + 最关键的一条理由。
```

### 7.16 故障排查提示词（某个任务卡住时用）

```text
你是 AETHER-CAD Phase 15A 的排障助手。任务 T<N> 卡住了，症状如下（Lead 粘贴）：
<症状>

【必读】PHASE15_HANDOVER.md §9（停损规则与已知坑）、T15.0b_contract.md 相关决策、
docs/evidence/plan_review/CADRUM_API_SURVEY.md（先查 API 是不是真的存在/行为是不是真的如此）。

【你要做的】
1. 先判断是"环境问题"还是"代码问题"还是"契约理解错了"：
   - 环境：是不是忘了 OCCT_ROOT？是不是 -j 太高 OOM？TMP 是不是 POSIX 路径？是不是在错误的写域？
   - 代码：最小复现（写一个 10 行的 probe 放在 target/review/probe 里，不要动产品树）。
   - 契约：拿实测结果对照契约原文，指出哪一条不成立。
2. 给 Lead 三个选项：修法 A / 修法 B / 放弃并缩小范围，每个写清代价与风险。
3. **不许编造实测值**；跑不出来就说跑不出来。

【输出】直接回话（不要写文件），≤40 行。
```

---

## 8. 每个任务的"算完成"定义（Lead 验收清单）

一个任务只有同时满足下面 6 条才算完成：

1. **代码在 master 上**（`git log --oneline` 能看到那笔 commit），且 `git worktree list` 里那个 worktree 已移除。
2. **`docs/evidence/T<ID>.log` 在 commit 里**，含：失败测试的原始输出、通过后的计数、实测数字。
3. **实现者声明的门禁你能独立复现**（自己跑一遍，数字一致）。
4. **审查者写了 PASS**（`docs/evidence/plan_review/T<ID>_REVIEW.md`）。
5. **`cargo test -j 1 --workspace` 既有 178 个测试仍全绿**（这是每个任务的门禁，不是只有 T11 才看）。
6. **没有放宽任何断言**（审查者确认 + 你自己 `git show` 抽查）。

---

## 9. 停损规则与已知坑

### 9.1 停损

| 情形 | 处理 |
|---|---|
| `cargo build` 开始下载 OCCT | 立即停，检查 `OCCT_ROOT`（§3 bootstrap） |
| 同一任务超过预估 **2 倍**时间未收敛 | 提交已完成部分、标 `PARTIAL`，向用户报告并重估 |
| 发现契约 D1–D16 任一条不成立 | **停止该任务**，记录实测，找用户改契约；**不许在代码里偷偷绕过** |
| 任务让既有 178 变红且 30 分钟内修不好 | `git revert` 该任务，标 `blocked`，继续别的任务 |
| 实现者说"做完了"但 `git show --stat` 对不上 | 视为没做，打回 |

### 9.2 已知坑（都是这台机器/这个库上真实发生过的）

1. **`-j` 太大 → OOM**：`memory allocation of 2097152 bytes failed`。改 `-j 1` 重来；若 target 损坏，`cargo clean -p <crate>`。
2. **TMP 用 POSIX 路径 → LNK1104**。
3. **`grep -c` 计数 0 时退出码 1** → 脚本里写 `test "$(… || true)" -eq 0`，否则"期望 0"会假失败。
4. **`cargo test --workspace --features occt` 在虚拟 workspace 上不合法** → 必须落到 `-p <package>`。
5. **`cadrum::Error` 没有 `PartialEq`/`Clone`** → 只能 `matches!` + `to_string().contains(..)`；变体名是 `Tesselation`（少一个 s）。
6. **`Face` 没有 `Clone`；`Edge::clone()` 是深拷贝** → 克隆出的边对原 solid 是 foreign edge，`fillet_edges` 会报 `"MakeFillet did not complete"`。边/面只能在同一次借用内直接传给操作。
7. **`Solid::bounding_box()` 带公差**（外抽壳 bbox 是 `[-2.000001, …]`）→ bbox 断言用 `≤1e-5`，不许写"完全相等"。
8. **`Solid::sew` 对多壳实体假阴性**（`"result contains more than one shell"`）→ 这是文档已声明的限制，不是 bug。
9. **`read_step` 读不到实体返回 `Ok(vec![])`** → 必须显式拒绝空 Vec。
10. **`shell` 的"封闭盒必 Err"是错的**：封闭盒 `-2` 会成功（100×80×50 → 64384）；只有几何塌陷（`-30`）才 Err。
11. **`write_step` 只写一个 `COMPOUND`、产品名硬编码 `"COMPOUND"`** → 装配级 STEP 的命名/层级 cadrum 给不了，别试图用它替代 `StepPart21Writer` 的装配导出。
12. **CATIA 常驻 31 个进程** → 永远不要 `Quit()`（T11 也不需要跑 CATIA）。
13. **子代理会"报告成功但没改文件"** → 永远先 `git show --stat` 再相信它。

---

## 10. 最终完成宣言（Phase 15A 的验收清单）

全部满足才算 Phase 15A 完成：

**A. 功能**
- [ ] 圆角是真圆弧：OCCT 后端 `r=6, L=80` 切除量 = `618.0532894154`（1e-6）
- [ ] 倒角真的实现（不是 trait 默认的静默 no-op）
- [ ] 抽壳向内且拒绝塌陷/无变化（`-2` → 49792；`-40` → Err；封闭盒 `-30` → Err）
- [ ] 惯量可用（世界原点、单位密度；平移盒 `Iyy=4.4166666667e11`）
- [ ] 布尔对 `NotOne(n)` / `union(a,a)` / 空结果都给结构化错误，不静默
- [ ] 选择器 11 个谓词可用，`FromFeature`/`Vertices`/曲面 `NormalParallel`/圆边 `EdgeParallel` 显式 Err
- [ ] `AutoKernel` 按能力路由（圆角/倒角/抽壳/指标/导出 OCCT-first），20 行矩阵全部有实现
- [ ] 句柄两后端不冲突；mixed-handle 流水（box→fillet→boolean）正确
- [ ] 产品路径（MCP/HTTP/DSL）在 `--features occt` 下真的走 AutoKernel（T5.5）

**B. 门禁**
- [ ] 导出往返门 6 个特征组合 `<1e-9`，负向对照能抓住"抽壳导出写原体"
- [ ] STEP 里不出现 `FACETED_BREP`（白名单本阶段为空）
- [ ] `is_watertight` 的假阴性限制写进文档且被测试固定

**C. 回归**
- [ ] 默认构建（无 feature）：既有 **178** 个测试全绿、一字未改
- [ ] `--features occt`：新增测试全绿
- [ ] `cargo fmt --all -- --check` 与 `cargo clippy -j 2 --workspace --all-targets -- -D warnings` 全绿
- [ ] 82 件三总装仍 `exit 0`、`FACETED_BREP` 仍 7/82（世界 2 未迁移，数字不该变）

**D. 证据**
- [ ] `docs/evidence/T1.log` … `T11.log` 齐全，含原始输出
- [ ] 每个任务有 PASS 审查记录 `docs/evidence/plan_review/T<N>_REVIEW.md`
- [ ] `docs/evidence/T6.5_assertion_ownership.md` 齐全
- [ ] `docs/evidence/T11.log` 含最终两套门禁输出

**E. 诚实**
- [ ] 所有"未验证"（如 CI 未实跑、≈48 的实测值、EdgeConvexity 选哪条路）在日志里明确写出
- [ ] 没有放宽的断言、没有 `#[ignore]`、没有硬编码通过值

---

## 11. 后续阶段（不在本文范围，别顺手做）

| 阶段 | 内容 | 依据 |
|---|---|---|
| **Phase 15B / TB1** | 干涉窄相：任意三角网格-网格求交（BVH + 三角对 + 深度） | 计划 `### TB1` |
| **Phase 15B / TB2** | 图纸最小闭环：HLR 视图 + 尺寸 + 标题栏 + DXF | 计划 `### TB2` |
| **Phase 15C** | 82 件装配迁移（机制已重写：替换 9 个自由函数构造入口 + 48 处 `BRepSolid`；先定义 `ChassisPartRecord` 字段语义；装配 STEP 仍用解析 writer） | `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md` 的 `## 7.` 一节，14–22 天 |
| 需要 fork cadrum 的事 | 真水密（`BRepCheck`）、壳数、面-边邻接、变半径圆角、拔模 | `CADRUM_API_SURVEY.md` §4.1（便宜，但要动 C++ 工具链） |

---

## 12. 进度追踪表（接手代理必须每完成一个任务就更新）

**怎么判断某任务其实已经做完了**（如果你是在中途接手）：
```bash
git log --oneline --grep='merge task/'          # 已合并的任务
ls crates/aether-kernel-occt/src/ 2>/dev/null    # T1 是否已建
ls docs/evidence/T*.log 2>/dev/null              # 哪些任务落了证据
git worktree list                                # 有没有半成品 worktree
```
三个信号一致才算"已完成"：**merge commit 存在 + 证据日志存在 + 对应文件存在**。只有一部分 → 视为 `⚠️ PARTIAL`，先补齐再继续。

| 任务 | 状态 | commit | 审查 | 备注 |
|---|---|---|---|---|
| T0b | ✅ bootstrap 完成 | `docs/evidence/T0b_baseline.log` | — | HEAD `e4c6c2e`（代码 == `8cb8fc7`）· OCCT 预置 472 MB 就位 · **178 passed / 0 failed** |
| T1 | ✅ 已合并+审查 PASS | `ff9feaf`（merge `f5c415f`） | `docs/evidence/plan_review/T1_REVIEW.md` = PASS | 冷构建 2m02s；5 新测试；`--workspace` 183 passed（按测试名核对：既有 178 一个不少）；审查者另用独立探针复验了世界原点惯量（平移后 `Iyy=4.416666666666666e11`）与 `read_step` 空实体防线 |
| T2 | ✅ 已合并+审查 PASS | `d218e4c`（merge `2350272`） | `T2_REVIEW.md` = PASS | 19 tests；`build_vec` 三分支结构化错误；STEP 往返 **2.939e-16**；外切体积 rel **2.91e-16**；封闭双壳 `64384`/`false` 假阴性已固定 |
| T3 | ✅ 已合并+审查 PASS | `f10e3cd`（merge `3685201`） | `T3_REVIEW.md` = PASS | 圆角切除 **618.053289415349**、倒角 **640**、抽壳 **49792**、封闭盒 `-2`→64384/`-30`→Err、平移后 `Iyy=4.416666666667e11`；30 处 `TEMP-SELECTOR` 交 T4.5 |
| T4 | ✅ 已合并+审查 PASS | `324ecb1`+`3bb2e41`（merge `113aa9c`） | `T4_REVIEW.md` = PASS | **发现 D16 失败模式复活**：`evaluator.rs:296` 的 DSL 默认 fillet 选择器就是 `EdgeConvexity(Convex)`，原本选 (a) 恒 Err 会让产品路径回退解析、拿到的仍是折面圆角。改为契约 D7.5 的 (b) 双探针推导（`d=normalize(n1−n2)`，`contains(m±εd)` 双双命中=凹/双双未命中=凸；survey §3.3 的 `n1+n2` 配方实测无效）。审查者用 1439 个角度扫描独立验证判据 |
| T2m | ✅ 已合并+审查 PASS | `27bfbab`+`ee85718`（merge `0dfebb3`+`ae478f3`） | `T2m_REVIEW.md` = PASS | 57 passed；`dihedral` 盒棱 = **270°**（外二面角，与解析后端 `brep.rs:856` 一致；§7.5 任务书的 90° 是错的）；⚠️ **`edge_polylines` 双后端布局不一致**（解析= stride-7 含 edge_id 无 NaN；OCCT= NaN 分隔折线，契约 D9.1 强制）→ GUI 消费方待查 |
| T10a | ✅ 已合并+审查 PASS | `783f3ac`（merge `58f9087`） | `T10a_REVIEW.md` = PASS | 空壳 rlib 120 KiB vs 默认 3.99 MiB；`--no-default-features` 下 `cargo tree` 无 cadrum；**空壳 20/20 方法全部显式 `Err`**（含 3 个 trait 默认 `Ok(base)` 的静默 no-op 方法都被覆写） |
| T4.5 | ✅ 已合并+审查 PASS | `9161cf1`（merge `d19b893`） | `T4.5_REVIEW.md` = PASS | `grep TEMP-SELECTOR\|longest_top_edge_id` 无输出；A=4 边→V_A=305.958794442 / B=1 边→V_B=68.672587713（比值 4.455）；T3 的 10 条断言全保持；补了 `POSITION_TOL_MM` 死代码删除与 `query_selector().len()==1` |
| T5 | ✅ 已合并+审查 PASS | `033c3ac`（merge `516d793`） | `T5_REVIEW.md` = PASS | 圆角真圆弧 399381.946710585；**自愈实测 48.013683593750**（契约推算 48.02，偏差 0.013%）；桥误差 **8.678e-16**；`read_step` 实测回落 OCCT；默认 `cargo tree` cadrum=**0**。审查者破坏性验证：改成解析优先后体积变 399156.4675298（少 **225.479 mm³**）→ 测试变红 |
| T10b1 | ✅ 已合并+审查 PASS | `91c36a2`（merge `5f572b5`） | `T10b1_REVIEW.md` = PASS | 四级 `occt` 转发 app→{kernel,mcp,lang}；默认树 `-p aether-app` cadrum=0、`--features occt`=1；偏离 plan 的 `default-features=false`（plan 该条字面不可实现，审查者反事实实验确认）；审查者按**测试名**与基线 diff=0 核对既有 178 |
| T10b1 | ☐ | | | |
| T5.5 | ✅ 已合并+审查 PASS | `a0e1209`（merge `25da9b5`） | `T5.5_REVIEW.md` = PASS | 产品路径在 `--features occt` 下真的走 AutoKernel（smoke 实测 `backend_of==Occt`、`/api/export/stp` 29945 B 含 `MANIFOLD_SOLID_BREP`）；8 个 `active_solid` 消费点全部改走 trait；5 项解析专属能力显式 `tool_unsupported`（无静默空）。**审查挖出 P1–P4 四个更深缺陷（见 §12c）** |
| T6 | ✅ 已合并+审查 PASS | `a38900e`（merge `a638a84`） | `T6_REVIEW.md` = PASS | 6 组合往返相对差最大 **8.308e-11**（<1e-9）；负向对照「抽壳件换父体 STEP」相对差 **7.033419** 被抓；白名单 15 B `{"entries": []}`；审查者把负向对照期望反转跑出 `exit 101` 证明不静默放行 |
| T6.5 | ✅ 已合并（待审查） | `9939812`（merge `0b9dc83`） | | 3 处 `cfg` 门停（capability_boundary_eval 文件级 / gold_11 函数级 / mcp server 测试模块级，各写原因）；`--features occt`：app **58 passed**、mcp **21 passed** 全绿；新增 `occt_capability_eval` 7 条（N=7）；**再挖出 4 个缺陷 A–D（见 §12c）** |
| T10b2 | ✅ 已合并+审查 PASS | `37b4f52`（merge `8c8e47a`） | `T10b2_REVIEW.md` = PASS | `ci.yml` 纯插入 135 行/0 删除；CI 未实跑（如实声明）；**已实测下载核对 Linux 预编译资产**：21,748,928 B、sha256 与 GitHub API 一致、tar 布局 OK |
| T3b | ✅ 已合并 + CHANGES 已修 | `f5b1a26`（merge `f8499cd`）→ Lead 修复 `ee5b7de` | `T3b_REVIEW.md` = **CHANGES_REQUIRED**（1 条阻断项） | 修掉 **P2**（退化边 per-edge 容错）与 **P3**（fillet/chamfer 结果量值不变量）。P3 修复前实测：`100×80×6` 盒 `r=3.5/4/5` 返回 `Ok` 但体积 62k/78k/76.5k vs 输入 48k。**审查者抓出阻断项**：体积不变量无条件套用会误杀合法**凹圆角**（DSL 支持 `target=edges(concave)`）→ Lead 已修（`selection_is_all_convex` 逐条探凸凹，仅全凸时启用体积不变量）+ 补回归护栏 `concave_fillet_adds_material_and_is_not_rejected` |
| T11 | ✅ 完成（Lead 亲做） | 最终树（收尾后） | — | fmt=0 · clippy 默认/occt 均 0 · `cargo test --workspace` **241/0** · occt(app+kernel+kernel-occt) **188/0** · occt(mcp) **25/0** · 既有 178 按测试名 **missing=0** · 82 件三总装 exit 0、FACETED **7/82**。证据 `docs/evidence/T11.log`（§9 = 收尾项）+ `T11_final_gates.log`；交付报告 `docs/PHASE15A_REPORT.md` |

**状态取值**：`☐ 未开始` / `🔄 进行中` / `✅ 已合并+审查 PASS` / `⚠️ PARTIAL` / `⛔ blocked`

---

## 12b. 执行期发现的契约勘误与错误指令（重要：不要按错的那条做）

执行过程中发现**权威文件本身有 7 处错误**。代码按"契约意图"实现，逐条记录在此。**WP-S13 已把 7 条全部落进各自正文**（下表最后一列给出落点，均为 2026-12-06 的正文修订，不是只在勘误表里记录）；因此"不要按错的那条做"现在由正文本身保证，本表保留为执行期审计记录。

| # | 出处 | 错误内容 | 实测依据 | 实际采取 | 落正文（WP-S13） |
|---|---|---|---|---|---|
| 1 | 契约 **D9.1** 表 | `edge_polylines` 要求"保留 NaN 分隔" | 解析后端 `brep.rs` 的 `edge_polylines` 生成路径 与契约**自己的** mock `aether-contracts` 夹具 与 GUI `Viewport3D` 折线解析 **三方都是 stride-7**（起终点 xyz + edge_id，无 NaN） | 按 **stride-7** 实现（T2m 追加 `ee85718`）。D9.1 那行应改为 stride-7 | **`docs/evidence/T15.0b_contract.md:397`**（Contract v3.1 · D9.1 修订；钉住测试 `mesh_maps_to_the_contract_with_default_tessellation`） |
| 2 | 交接 **§7.3** / 计划 T3 brief | "用 T1 的 `longest_top_edge_id` 临时取边" | 该函数取**全局最长边**（100×80×50 盒上是 100 mm，切除 `772.5666`），而验收值 `618.0532894154` 对应 **L=80** 的边，数学不相容 | T3 改用确定性几何规则（顶面 x=min_x 的 80 mm 边），实测 `618.053289415349` | **`docs/PHASE15_HANDOVER.md:345`** + **`docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md:352`** |
| 3 | 交接 **§7.3** | selector 示例 `And(EdgeParallel{[0,1,0]}, WithinSphere{[50,40,50], r=60})` "只罩住那一条" | `WithinSphere` 对边用**中点距离**；两条顶面 Y 向边中点 `(0,40,50)`/`(100,40,50)` 到 `[50,40,50]` 都是 50 ≤ 60 → **选中 2 条** | 改用 `center=[0,40,50], r=10`（T4 实测 1 条） | **`docs/PHASE15_HANDOVER.md:354`** + **`docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md:317`** |
| 4 | survey **§3.3(b)** | `EdgeConvexity` 用 `n = n1+n2` 方向探针，"凸→体外、凹→体内" | 该方向对凸边和凹边**都指向空腔**，两种情况 `contains` 都是 false（符号不可分） | 改用 `d = normalize(n1−n2)` 双探针：双双未命中=凸、双双命中=凹、不一致=Err（T4 追加 `3bb2e41`，审查者 1439 角扫描验证） | **`docs/evidence/plan_review/CADRUM_API_SURVEY.md:692`**（勘误 #4 修正配方） |
| 5 | 计划 **T2m brief** 测试 4 | "`dihedral_angle_deg` 对盒是 90°" | 解析后端 `brep.rs` 用**外二面角** `180±bend`，凸 90° 棱 = **270°** | 按 270° 实现（与解析后端一致），否则同一 DSL 在两后端得到相反的凸凹语义 | **`docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md:437`**（勘误 #5）；钉住测试 `face_and_edge_metadata_are_populated` |
| 6 | 契约 **D15.5** vs **D4.4** | D15.5 要求 `apply_shell` 空选择器必须 `Err`；D4.4 要求"封闭盒 `-2` 是 `Ok`（64384）" | 逐字执行 D15.5 会让"封闭抽壳"这条路径不可达 | 公开 API 严格按 D15.5（空选择器 `Err`）；封闭抽壳的几何事实用 `features.rs` 内部 `shell_core` 单元测试固定（`-2`→64384、`-30`→Err） | **`docs/evidence/T15.0b_contract.md:427`**（Contract v3.1 · D15.5/D4.4 澄清）；钉住测试 `features::tests::sealed_box_shell_with_two_mm_is_a_closed_hollow_body` |
| 7 | 契约 **D7.5(b)** | "对'非恰好两面相邻'的边返 `Err`" | 解析后端对同类边是 `convexity: SmoothTangent`（`brep.rs` 的 1 邻面分支），本 crate 的 `edge_metadata` 也是 `SmoothTangent`（D9.2）；逐字返 `Err` 会让**任何含缝边的体上 `EdgeConvexity` 整查询失败** → DSL 默认圆角回退解析 → 折面圆角复活（正是 D16 要防的） | 改为 **1 邻面边 = `SmoothTangent`**（`Convex`/`Concave` 不选中它，`SmoothTangent` 选中），与解析后端一致。修好后 `capability_boundary_eval` 的 live 管线在 `--features occt` 下**恢复通过**（T11 期间撤销了该文件的 `cfg` 门停） | **`docs/evidence/T15.0b_contract.md:411`**（Contract v3.1 · D7.5 修订）+ **`docs/evidence/plan_review/CADRUM_API_SURVEY.md:710`**；钉住测试 `seam_edges_are_smooth_not_an_error` |

**另有 2 条环境级事实（不是文档错误，但会毁掉门禁可信度）**：
- **共享 `CARGO_TARGET_DIR` + 并行 worktree 会互相覆盖同名编译产物**（3 个任务独立复现：自己的测试链接到别的 worktree 的 rlib，出现本 worktree 不存在的源码行号/测试名）。→ 并行实现/审查一律用**私有 target 目录**，合并后的权威门禁由 Lead 在无并发时跑。
- 本机 `G:\newcad\target` 曾因 Windows 文件权限缺 `WRITE_OWNER` 导致连 `mkdir` 都被拒（已用 ACL 修复脚本修好，恢复目录 `G:\dsh-acl-recovery`）。

---

## 12c. 执行期实测出、但**不在契约与计划覆盖范围内**的深层缺陷（最终验收必须如实交代）

这些是审查者/实现者用独立探针实测发现的，**不是**任务自报的完成项。逐条标注处置状态：

| # | 缺陷 | 实测证据 | 严重度 | 本阶段处置 |
|---|---|---|---|---|
| P2 | `edge_metadata` 遇到一条 **0 长度采样边**就把整个通道判 `Err`，经 `export_snapshot` 拖垮整个 `/api/evaluate` | `100×80×6` 盒 `fillet(全凸边, r=2)`：OCCT 成功、实体健康（vol 47372、watertight、STEP 合法），但 `edge_metadata` 报 `"the sampling of edge … has zero length"` | 高 | **T3b 修**：per-edge 容错（长度 0 / 切线 0 / SmoothTangent / 中点取起点），不再毒死整通道 |
| P3 | `apply_fillet`/`apply_chamfer` **没有结果量值不变量**：OCCT 返回 `Ok` 但几何非法 | `100×80×6` 盒 `fillet(全凸边, r=3.5/4/5)` → `Ok` 但体积 ~78k > 盒 48k、bbox 伸出盒外、`watertight=false` | 高 | **T3b 修**：加"体积不得增大 + bbox 不得超出输入"两条不变量，违反即 `Err` |
| A | `"changed nothing"` 不变量在 **STEP 桥接体**上不触发 | `t=-40` 产品路径（桥接体）返回 `Ok` 349629.63；直接 `OcctKernel` 建的同尺寸盒才 `Err(unchanged)` | 中 | ✅ **已修**：`apply_shell` 增加**分轴**几何前条件（开放轴需 `|t| <` 该轴尺寸、闭合轴需 `2|t| <`，比较前扣掉松 bbox 公差），在 no-op 守卫**之后**判定（保留直建盒的 "changed nothing" 诊断），违反即 `Err("apply_shell: impossible thickness: …")`；`AutoKernel` 对该前缀**不回退解析**。护栏 `open_top_shell_feasibility_is_per_axis`：`t=2/30/35/39` 合法、`t=40` 拒绝 |
| C | STEP 桥**引入缝边**（1 邻面），`EdgeConvexity` 对这类边让**整条选择器** `Err`（契约 D7.5 要求"非恰好两面相邻 → Err"） | 带孔阀体管线 `extrude→drill→fillet` 在 OCCT 模式失败，`EdgeConvexity: edge … shared by 1 face(s)` | 中高 | ✅ **已修**（勘误 #7）：1 邻面边分类为 `SmoothTangent`（与解析后端 `brep.rs:829` 一致）。修后 `capability_boundary_eval` 的 live 管线在 `--features occt` 下通过，该文件的 `cfg` 门停已撤销 |
| D | OCCT 倒角对桥接阀体的 4 条底边 `d=1`/`d=0.5` 均拒绝 | `Chamfer failed: distance=… does not fit the local geometry on 4 edge(s)` | 中 | 记录；属 OCCT 几何限制，回退被 D15.4 明确禁止（静默夹紧），故 `Err` 是正确行为 |
| E | 抽壳前条件的 `open_axis` 用"开面法向的主轴"近似判定，不检查该开面是否真的横跨整个轴 | 小开面/斜开面（例如盲孔孔底）可能被当成"该轴开放"，使该轴只需 `|t| < extent` 而非 `2|t| <`，**理论上**可能放行一个在闭合方向上塌陷的抽壳 | 已用 `100×200×200` + `10×10` 小盲孔测过 `t=10/30/49`（均 Ok、体积正确）与 `t≥50`（OCCT no-op → 解析塌陷 Err），**未能构造出被接受的自交体**；登记为已知限制（更严格的做法是按开面的实际包围范围判定轴覆盖） |
| P1 | `AutoKernel` 不暴露解析句柄的只读访问器，故 OCCT 模式下**即使是解析句柄**也拿不到 `BRepSolid`；5 项解析专属能力（精确剖面 / G0-G2 连续 / 曲率 / SDF 包络 / IGES+HLR）一刀切 `tool_unsupported` | `aether-mcp --features occt` 3 条测试因此红 | 中 | 记录 + `cfg` 门停（T6.5 归属表已写明）。修法：给 `AutoKernel` 加只读诊断接口（T5 写域）并在契约里加一条，留给后续 |

---

## 13. 一页速查（贴在显示器上的那种）

```
环境：export PATH=/c/Users/zsfzr/.cargo/bin:$PATH
      TMP='G:\newcad\target\tmp'  TEMP=同  OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_..._MD'
      CARGO_TARGET_DIR=G:/newcad/target   cargo -j 1（clippy -j 2）
流程：worktree → subagent(§7.x) → Lead 复核 git show --stat → 审查者(§7.15) → merge --no-ff → 全量 178
铁律：不放宽断言 / 既有 178 一字不改 / OCCT 的 Ok 也要验 / 子代理说的必须复核 / 证据进 git
数字：400000 · 49792 · 618.0532894154 · 1.1866666667e9 · 4.4166666667e11 · 1e-9 · 178
别做：82 件迁移(15C) / 图纸(15B) / 干涉(15B) / 改契约 / 启用 cadrum source feature / CATIA Quit()
```
