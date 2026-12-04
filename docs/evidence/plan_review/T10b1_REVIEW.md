# T10b1 独立审查（OCCT 后端 opt-in feature 的四级传播）

## 结论：PASS

**审查对象**：worktree `G:\newcad\.worktrees\t10b1`（分支 `task/t10b1`），被审提交 **`91c36a2`**
`build: gate the OCCT backend behind an opt-in feature across the workspace`（父提交 `516d793` = merge task/t5）；
已合入 master 的 merge commit **`5f572b5`**（parents = `516d793 91c36a2`，`git diff 91c36a2 5f572b5 -- <4 个被改文件>` 为空 → master 内容与 `91c36a2` 相同）。
**审查者立场**：未参与 T10b1 实现。以下所有数字均为审查者在**私有 target 目录**上独立重跑得到；实现者的 `T10b1.log` 只当作"待核对声明"。
**审查时间**：2026-12-05 02:12–02:35（Asia/Shanghai）。
**审查结束时**：worktree HEAD 仍为 `91c36a2`，`git status --porcelain` 为空，`git diff HEAD --stat` 为 0 行 → 未改产品代码、未改受审提交。

**测量环境**（刻意与实现者隔离）：

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"                 # Rust 1.99.0 (b940084d7 2026-09-28) / cargo 1.99.0
export TMP='G:\newcad\target\tmp'; export TEMP='G:\newcad\target\tmp'
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target/t10b1-review-private  # ★ 私有 target，从零冷编（与实现者的 t10b1-gates 不同）
cd /g/newcad/.worktrees/t10b1
# 所有 cargo 均 -j 1；只有 cargo tree / metadata 用了另一个空目录 G:/newcad/target/t10b1-review-metadata（不编译）
```

---

## 复现结果（命令 + 真实输出片段 + 用的 target 目录）

> **target 目录**：验收类结果全部来自 **`G:/newcad/target/t10b1-review-private`**（私有、冷启动，首次 `--features occt` 构建 4m44s 即为证）。
> 另两个 scratch 目录只做 `cargo tree` / `cargo metadata` / 反事实实验，用完已删：`G:/newcad/target/t10b1-review-metadata`、`G:/newcad/target/t10b1-review-base`。
> 原始日志（未提交）：`G:/newcad/target/tmp/t10b1_review_gates.log`、`..._workspace_test.log`、`..._kernel_occt_test.log`、`..._list.log`。

### 0. 写域核对（`git show --stat 91c36a2`）—— 零越界

```text
 crates/aether-app/Cargo.toml  |   6 +
 crates/aether-lang/Cargo.toml |   6 +
 crates/aether-mcp/Cargo.toml  |   6 +
 docs/evidence/T10b1.log       | 596 ++++++++++++++++++++++++++++++++++++++++++
 4 files changed, 614 insertions(+)

$ git show --numstat 91c36a2 | tail -4
6	0	crates/aether-app/Cargo.toml
6	0	crates/aether-lang/Cargo.toml
6	0	crates/aether-mcp/Cargo.toml
596	0	docs/evidence/T10b1.log
```

- 与任务书写域（`crates/{aether-app,aether-lang,aether-mcp}/Cargo.toml` + `docs/evidence/T10b1.log`）**逐字一致**。
- **删除行数 = 0**（4 个文件全是纯新增）→ 结构上不可能放宽/删除断言。
- `git diff --name-only 516d793 91c36a2 -- '*.rs'` = **0 个文件**（没有碰任何 crate 源码、测试、`lib.rs`、`auto_kernel.rs`）；
  `git diff --stat 516d793 91c36a2 -- Cargo.lock` = 空（**没有 `Cargo.lock` 夹带**）；根 `Cargo.toml` 未改（虚拟 workspace，本任务确实无需改）。
- `git show 91c36a2 | grep -E '^\+.*#\[ignore\]|^-.*(assert|debug_assert)'` 唯一命中是日志正文里的一句自述，**无 `#[ignore]`、无断言改动**。
- `docs/evidence/T10b1.log` 确在 commit 内（596 行新增）；worktree 干净 → 文件内容 == commit 内容。

### 1. 依赖树门禁（D14 的核心命题：默认不拉 OCCT）

```text
$ cargo tree -p aether-app | grep -c cadrum
0
$ cargo tree -p aether-app | grep -c aether-kernel-occt
0
$ cargo tree -p aether-app --features occt | grep -c cadrum
1
│   │   ├── aether-kernel-occt v0.1.0 (...\crates\aether-kernel-occt)
│   │   │   └── cadrum v0.9.2
$ cargo tree -p aether-kernel | grep -c cadrum
0
$ cargo tree -p aether-kernel --no-default-features | grep -c cadrum
0
$ cargo tree -p aether-app --no-default-features | grep -c cadrum        # T10b2 预检（PLAN_REVIEW_2 S6）
0
$ cargo tree -p aether-app --no-default-features | grep -c aether-kernel-occt
0
```

四级各自单独 opt-in 都真的可达 `cadrum`（不是只有 app 一条路）：

```text
aether-kernel --features occt : cadrum=1
aether-lang   --features occt : cadrum=1
aether-mcp    --features occt : cadrum=1
aether-app    --features occt : cadrum=1
```

**feature 级复核**（比包级更强）：默认树下 `cargo tree -e features -p aether-app | grep -c 'feature "occt"'` = **0**；
`--features occt` 下出现 `aether-kernel-occt feature "occt"` 与 `cadrum v0.9.2`。
另有 `cargo metadata --no-deps` 独立解析（不读源码）：

```text
aether-kernel features = {"default":["pure-rust-kernel"], "occt":["dep:aether-kernel-occt"], "occt-sys":[], "pure-rust-kernel":[]}
aether-kernel dep aether-kernel-occt: optional=True features=[]
aether-kernel-occt features = {"default":["occt"], "occt":["dep:cadrum"]};  dep cadrum optional=True req==0.9.2
aether-lang features = {"occt":["aether-kernel/occt"]}                 dep aether-kernel default_features=True
aether-mcp  features = {"occt":["aether-kernel/occt","aether-lang/occt"]}
aether-app  features = {"occt":["aether-kernel/occt","aether-mcp/occt","aether-lang/occt"]}
```

→ **`occt` 不出现在任何一级的 `default` 里**（唯一含 occt 的 default 是 `aether-kernel-occt` 自己的 `default=["occt"]`，这是 T10a 的设计、契约 D14.2 明确承认 workspace 总数会含新 crate）；三个下游 crate 根本没有 `default` 键（改成空 default 前后语义都是"空集"）。

### 2. 构建门禁

```text
$ cargo build -j 1 -p aether-app --features occt
   ...
   Compiling aether-kernel-occt v0.1.0 (...\crates\aether-kernel-occt)
   Compiling cadrum v0.9.2
   Compiling aether-app v0.1.0 (...\crates\aether-app)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4m 44s
BUILD_OCCT_EXIT=0
```

（实现者日志 §3.3 记的是 4m41s；不同私有 target、同样是冷编，**一致**。）

```text
$ cargo build -j 1 -p aether-kernel --no-default-features
   Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 01s      # 计划 T10b1 brief 第 4 条
BUILD_NODEF_EXIT=0
$ cargo build -j 1 -p aether-lang --features occt     → EXIT=0 (1.67s)
$ cargo build -j 1 -p aether-mcp  --features occt     → EXIT=0 (0.26s)   # 与日志 §4.2 的 0.26s 逐字相同
$ cargo build -j 1 -p aether-kernel --features occt   → EXIT=0 (0.16s)
$ cargo fmt --all -- --check                          → FMT_EXIT=0
```

### 3. 全量测试（默认构建）—— 43 suites / 236 passed / 0 failed，且**按测试名**核对

```text
$ cargo test -j 1 --workspace
WORKSPACE_TEST_EXIT=0
suites=43
sum_passed=236
sum_failed=0
any_FAILED=0
ignored_total=0
```

**逐套件**（我跑出的 43 条 `test result:` 顺序与 `T10b1.log` §3.4 列出的 43 条**逐项完全相同**，脚本比对 `sequence identical: True`）：
`13,1,1,2,1,11,2,8,9,28,0,1,4,3,0,2,13,12,9,3,5,6,9,8,5,3,23,2,2,11,5,28,6` + 10 个 doc-test 段全 0。
其中 `aether-kernel-occt` = `6(lib)+9(boolean_step)+8(fatal_defects)+5(mesh_metadata)+3(primitives)+23(selector)+2(send_sync)+2(watertight)` = **58**，`236 − 58 = 178`。

**关键：不是只按总数减，我做了按测试名的核对**（实现者日志 §7.5 承认它自己没做）：

```text
# 从我的 236 条 "test ... ok" 行取名 → 全唯一（236 unique，无跨 suite 重名）
$ cargo test -j 1 -p aether-kernel-occt -- --list | grep -E ': test$'  → 58 个名字
# 差集：我的 236 − occt crate 58
my_existing178.txt 行数 = 178
# 与 T5 之前的 178 基线按名比对（基线取自 docs/evidence/plan_review/R6_workspace_test.log 的 178 条 "test ... ok"）
$ comm -3 baseline178_names.txt my_existing178.txt   →  0 行
baseline 名字与我这次通过的名字交集 = 178
baseline 名字在我这次跑里缺失 = 0
occt crate 的 58 个名字在默认 workspace 跑里未通过 = 0
```

→ **既有 178 个测试一个不少、全部 ok，且名字集合与 T5 之前的基线逐字相同**（不是"总数对得上"而已）。没有 `ignored`（`ignored_total=0`）。

**`auto_kernel.rs` 的门确实生效（两个方向都查了）**：

```text
默认:      Running tests\auto_kernel.rs → running 0 tests → test result: ok. 0 passed; 0 failed; ... ignored; ...
--features occt: Running tests\auto_kernel.rs → test result: ok. 15 passed; 0 failed; ...
$ cargo test -j 1 -p aether-kernel --features occt   → EXIT=0, 合计 66 passed
   （4+3+15+2+13+12+9+3+5 = 66，与日志 §4.3 及 T5.log §9.3 的 66 逐项一致）
```

`git show 91c36a2:crates/aether-kernel/tests/auto_kernel.rs | head -1` = `#![cfg(feature = "occt")]`（首行仍在，文件内 15 个 `#[test]`）。

### 4. 负向对照（改动前确实打不开 OCCT）——实现者的 §0 声明属实

我把 **base commit `516d793`** 导出到独立目录实测：

```text
$ cargo tree -p aether-app --features occt          # 在 516d793 上
error: the package 'aether-app' does not contain this feature: occt
help: packages with the missing feature: aether-kernel, aether-kernel-occt
$ cargo tree -p aether-app | grep -c cadrum          # 在 516d793 上
0
```

与 `T10b1.log` §0 引用的输出**逐字相同** → 本任务做的是"接通 opt-in 通道"，而不是"关一个本来开着的门"；默认 0 cadrum 在改动前就成立、改动后仍成立。

### 5. 合并保真

```text
$ git log -1 --format='%h parents: %p' 5f572b5   → 5f572b5 parents: 516d793 91c36a2
$ git diff --stat 5f572b5^1 5f572b5              → 就是那 4 个文件（614 insertions, 0 deletions）
$ git diff 91c36a2 5f572b5 -- <那 4 个文件>      → 空
```

---

## 关于 `default-features = false` 偏离的判断

**plan `## T10b1 brief` 第 3 条原文**：`aether-app/occt = [...]`，"每级依赖写 `default-features = false` + `features = ["occt"]`"。
实现者**没写**，在 `T10b1.log` §2 给了 4 条论证。我把它的论据逐条做了**独立实验**（反事实验证，在 `git archive` 出来的临时源码树上改 Cargo.toml，只跑 `cargo tree`/`cargo metadata`，不编译；产品代码一行未动，实验目录已删）。

### ①"`pure-rust-kernel` 是否真的零 `#[cfg]` 消费者"——**属实**

```text
$ grep -rn 'pure-rust-kernel' --include=*.rs crates/
GREP_EXIT=1        # 无任何输出
$ grep -rn 'occt-sys' --include=*.rs crates/
GREP_EXIT=1        # 同样零消费者（顺带证实另一个既有空 feature）
```

→ 关掉 `pure-rust-kernel` 今天不会打红任何测试（实现者也是这么说的，没有夸大）；但它是**已声明的既有 default**，在零收益前提下去改 feature 解析，确实属于"默认构建必须与今天完全一致"（交接 §2.2-2）之外的多余风险。

### ②"依赖 `aether-kernel` 的边共 5 条、其中 assembly/decompiler 不在写域"——**属实，而且我证明了后果**

```text
crates/aether-app/Cargo.toml:19        aether-kernel = { path = "../aether-kernel" }
crates/aether-assembly/Cargo.toml:12   aether-kernel = { path = "../aether-kernel" }   ← 不在 T10b1 写域
crates/aether-decompiler/Cargo.toml:12 aether-kernel = { path = "../aether-kernel" }   ← 不在 T10b1 写域
crates/aether-lang/Cargo.toml:19       aether-kernel = { path = "../aether-kernel" }
crates/aether-mcp/Cargo.toml:19        aether-kernel = { path = "../aether-kernel" }
```

**反事实实验 A**（把写域内三条边都加上 `default-features = false`）：

```text
$ cargo tree -e features -p aether-app  | grep -c pure-rust-kernel   → 1   # 装饰：assembly/decompiler 仍请求 default
$ cargo tree -e features -p aether-lang | grep -c pure-rust-kernel   → 0   # 同一份 manifest 换个 -p 就换了语义
$ cargo tree -e features -p aether-mcp  | grep -c pure-rust-kernel   → 1
$ cargo tree -p aether-app | grep -c cadrum                          → 0
```

→ 对 `-p aether-app`/`-p aether-mcp` 这个 flag **什么都不改变**（净 feature 解析不变）；对 `-p aether-lang` 却真的把内核既有 default 关掉 → **同一份 manifest 在不同命令下语义不一致**。实现者的判断逐条可复现。

### ③D14 的真实要求（默认不拉 OCCT）是否已结构性满足——**满足，并已独立实测**

见上文 §1：`occt` 不在任何一级 default；默认 `-p aether-app`/`-p aether-kernel` 树中 `cadrum`=0、`aether-kernel-occt`=0、`feature "occt"`=0；178 个既有测试按名全绿。

### ④（我没有停在这里，还验证了"字面执行 plan 会怎样"）

**反事实实验 B**（按 plan 字面在依赖边写 `default-features = false, features = ["occt"]`）：

```text
$ cargo tree -p aether-app | grep -c cadrum     → 1     # 默认构建直接拉 cadrum ⇒ 违反 D14！
$ cargo tree -p aether-lang | grep -c cadrum    → 1
$ cargo tree -p aether-kernel | grep -c cadrum  → 0     # 只有 kernel 自己还是干净的
```

→ **plan 第 3 条按字面不可实现**：Cargo 的依赖行 `features = [...]` 是**无条件**的，写上去就永久开启；"我的 feature 打开时才打开上游 feature"的唯一表达就是 `[features] occt = ["<dep>/occt"]`（正是本提交采用的写法）。这不是实现者偷懒，而是**照字面写会当场破坏 D14**。

### 判定：**偏离合理，不是偷懒**

- 偏离只影响"是否多写一个无功能作用的 flag"，**不影响任何 D14 保证**；三条论据全部经我独立实验成立，并额外证明了"字面照做反而违规"。
- 实现者**主动登记**了偏离（commit message + `T10b1.log` §2/§7.1），并诚实标出后续项（`aether-assembly`/`aether-decompiler` 无转发 feature，若要 `--no-default-features` 真正切断内核 default 必须同时改这两条边，出写域）。这不是"偷偷绕过"，符合交接 §9.1"发现契约/计划不成立→记录并上报"的精神（§12b 已有 6 条同类勘误）。
- **残余风险（建议 Lead 收口，不阻塞本任务）**：D14 的默认保证目前只靠"没人把 `occt` 加进任何 default"。建议 (a) 在 **T10b2 的 CI** 里把 **默认**树也做成门禁（`test "$(cargo tree -p aether-app | grep -c cadrum || true)" -eq 0`，而不只是 `--no-default-features`）；(b) 按 §12b 惯例把 plan/handover 里"每级依赖写 `default-features = false` + `features = ["occt"]`"改写成实际采用的写法，免得后续 T10b2/T11 审查者再来一次。

---

## 问题清单

**阻塞项：无。** 以下是全部观察到的问题，按严重度排列，均不改变 PASS 判定：

1. **[轻微·证据留痕]** `T10b1.log` §3.4 的全量测试只贴了 43 条 `test result:` 摘要，没有贴完整原始日志（`Running` 行 + 32 个 target 的全文）。交接 §8.2 要求"失败测试的原始输出、通过后的计数、实测数字"——本任务无失败测试、计数与数字都在，故不判违规；但**它 §7.5 自己承认"既有 178 是总数比对、未逐条比对测试名"**，这个缺口由本审查补上（见 §3，按名比对 diff=0 行）。建议后续任务直接把"按名比对"写进日志脚本。
2. **[文档·应改 plan]** plan `## T10b1 brief` 第 3 条的"每级依赖写 `default-features = false` + `features = ["occt"]`"**在 Cargo 里按字面不可实现，且字面照做会违反 D14**（实验 B）。建议把它改成实际写法（`[features] occt = [...]` 转发；不动任何 default-features），并按 §12b 记录为第 7 条勘误。**这不阻塞 T10b1**——是实现者正确识别了计划错误。
3. **[后续项·非本任务]** `aether-assembly` / `aether-decompiler` 没有 `occt` 转发 feature（不在 T10b1 写域，两 crate 目前也没有 `#[cfg(feature="occt")]` 源码）。若将来 Phase 15C 让它们进 AutoKernel 路径，必须补同样的转发。实现者已在 `T10b1.log` §7.2 登记。
4. **[使用口径·已由日志 §6 说明，建议 T11 遵守]** `aether-kernel-occt` 自身的 `default=["occt"]` 使 `cargo tree --workspace` 的 `cadrum` 默认为 1（我实测=1）。所以 D14 的门禁**只能按 `-p <产品 package>` 写**，不能按 `--workspace` 写。日志 §6 已明确这一点（我实测 `cargo tree --workspace --features occt` 在虚拟根上 exit 0，但同样不建议当门禁）。
5. **[观察·非问题]** 三个下游 crate 的 `occt` 转发有冗余（`aether-app/occt` 同时写 `aether-mcp/occt`、`aether-lang/occt`，而 mcp 已含 lang）。与 plan 第 3 条字面一致、无环、无副作用，不算缺陷。

**特别复核结论（逐条回答任务里点名要求核查的项）**：
- `occt` 在任何一级的 `default` 里？**否**（三个下游 crate 连 `default` 键都没有；唯一含 occt 的 default 是 `aether-kernel-occt` 自身，属 T10a 已审设计）。
- 默认 `cargo tree -p aether-app` 里有 `aether-kernel-occt` / `cadrum` 吗？**都没有（0/0）**，feature 级也是 0。
- 默认构建下 `crates/aether-kernel/tests/auto_kernel.rs` 是 0 个测试吗？**是（0 passed，门生效）**；`--features occt` 下 15 个全绿；`#![cfg(feature = "occt")]` 首行仍在。
- 三处转发链正确吗？**正确**：`app → {kernel, mcp, lang}`、`mcp → {kernel, lang}`、`lang → kernel`、`kernel → dep:aether-kernel-occt → cadrum`；依赖图是 DAG（kernel 不依赖任何上层），**无循环**（`cargo tree`/`cargo metadata` 全部 exit 0）。
- 有没有顺手改别的 crate 源码/放宽断言/`#[ignore]`/改 `Cargo.lock`？**全部没有**（`*.rs` 改动 0 个文件、删除行 0、`Cargo.lock` 无 diff、无 `#[ignore]`）。
- 43 suites / 236 passed / 0 failed 属实吗？**属实**，且**逐 suite 与日志逐项相同**、**178 既有测试按名与 T5 前基线完全相同**。

---

## 我无法判断的

1. **plan 作者写"`default-features = false` + `features = ["occt"]`"时的本意**：我能证明字面不可实现且会破坏 D14，也能证明实际写法满足 D14；但我无法知道作者是否另有（Cargo 表达不出的）意图，例如"为未来某天 occt 进 default 预埋防线"。若有，那也应由 T10b2 的 CI 门禁承担，而不是靠一个装饰性 flag。
2. **Lead/用户是否要求"plan 文本必须逐字执行"**：本项目的既有惯例是"代码按契约意图实现，偏差记 §12b 勘误"（已有 6 条先例），我按这个惯例判 PASS；若 Lead 采用更严格的"逐字"标准，则需要把问题清单 #2 升级为 CHANGES_REQUIRED（改文档而非改代码）。
3. **`aether-kernel-occt` 的 `default=["occt"]` 与 `--workspace` 口径的冲突是否要在 T11 处理**：这是 T10a 已审设计 + D14.2 的既有约定，属策略选择，不是 T10b1 能决定的。
4. **实现者日志里 `aether-target` 的具体构建时长**（4m41s）我无法逐秒复现，只能复现到同量级（4m44s，不同私有 target）——不构成疑点。

---

## 给 Lead 的最后一段话

**PASS。最关键的一条理由：D14 的核心命题"默认构建不拉 OCCT、默认仍是解析后端"被独立结构性验证并通过——默认 `-p aether-app` / `-p aether-kernel` 的依赖树里 `cadrum`=0、`aether-kernel-occt`=0、feature 级 `occt`=0，`--features occt` 时四级各自都可达 `cadrum v0.9.2` 且全部编译通过（app 冷编 4m44s，EXIT=0）；默认全量测试我复现为 43 suites / 236 passed / 0 failed，并且我没有停在总数上——用 R6 基线日志里的 178 个测试名逐条比对，既有 178 个测试一个不少、全部 ok、名字集合 diff = 0 行，`auto_kernel.rs` 在默认构建下确为 0 个测试、`--features occt` 下 15 个全绿（`-p aether-kernel --features occt` 合计 66 passed）。** 至于偏离 plan 字面的 `default-features = false`：我做了两轮反事实实验——字面照做会让默认 `-p aether-app` 直接拉进 `cadrum`（当场违反 D14），而只加 `default-features = false` 对 `-p aether-app`/`-p aether-mcp` 是纯装饰、对 `-p aether-lang` 反而让同一份 manifest 语义不一致；因此不写它是**正确取舍**，且实现者在 commit message 和日志 §2/§7 主动登记了偏离与后续项，不构成"偷懒/绕过"。唯一需要 Lead 顺手收口的是文档面：把 plan T10b1 第 3 条那条不可实现的写法按 §12b 勘误改正，并要求 T10b2 的 CI 把**默认树**（而不只是 `--no-default-features`）纳入门禁，把 D14 的默认保证固定下来——这两条都不影响本次合并。
