# T10b2 独立审查：纯解析构建验证 + OCCT 后端 CI

- 被审提交：`37b4f52`（`ci: build and test the OCCT backend behind a cached prebuilt asset`），
  合并 `8c8e47a`（第二父提交），父提交 `25da9b5`（与 `T10b2.log` 记录一致）。
- 审查时 master：`dfb55a1`。**本次只做只读复核 + 独立复跑，没有改任何产品代码/工作流/日志，没有提交。**
- 审查者未参与 T10b2 实现。
- 环境：Windows 10/11 + Rust 1.99.0 + `cargo -j 1` + `OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；
  **私有 target `G:/newcad/target/t10b2-review-private`（冷目录，无并发）**，按 §12b 避免共享 target 串产物。
- 复跑对象是**当前 master 树 `dfb55a1`**。理由：`git diff 37b4f52..HEAD -- .github/workflows/ci.yml docs/evidence/T10b2.log`
  = **0 行**，且两文件与 commit 版本 **git blob 相同**（ci.yml `655a91e2…`、T10b2.log `0ea2d787…`）；
  `git diff 37b4f52..HEAD -- '**/Cargo.toml' Cargo.lock` = **0 行**，feature 依赖图与审查时点完全一致，
  当前树复跑等价于审查时点复跑（Rust 源码有后续任务改动，只影响"能否编过"，不影响本次的 cadrum 计数门禁）。

---

## 结论：PASS

T10b2 的两条核心承诺都成立：

1. **本机纯解析构建门禁被独立复现**：5 条命令的 exit code 与 cadrum 计数与 `T10b2.log` §2 完全一致
   （`--no-default-features` 构建 EXIT=0 且树中 0 个 cadrum；默认树 0；`--features occt` 树 1；带 occt 构建 EXIT=0）。
2. **`ci.yml` 是真正的"纯插入、不碰既有门禁"**：`135 insertions(+) / 0 deletions`；既有 6 个 step 是新增 11 个 step 的
   **原对象、原顺序子序列**；fmt/clippy/test 三行命令**逐字节未变**；全文件仍只有 1 处 `Swatinem/rust-cache`；
   没有 `continue-on-error` / `--skip` / `#[ignore]` / `--no-run` 等掩盖红灯手法。

只有 P4 级（证据日志排版、一处计数标签、可选 hardening）问题，不影响门禁结论，见"问题清单"。

---

## 复现结果（命令 + 真实输出片段 + target 目录）

### 0. 提交范围

```text
$ git show --numstat --format='' 37b4f52
135     0       .github/workflows/ci.yml
891     0       docs/evidence/T10b2.log

$ git show --name-status --format='' 37b4f52
M       .github/workflows/ci.yml
A       docs/evidence/T10b2.log
```

- 只有 2 个文件，均落在任务书写域（`.github/workflows/ci.yml`、`docs/evidence/T10b2.log`），**无越界**。
- ci.yml 是纯插入（0 删除），T10b2.log 是新增文件（891 行、0 删除）。
- `git merge-base --is-ancestor 37b4f52 HEAD` → exit 0；`8c8e47a` 父提交为 `42d3b3b` + `37b4f52`；
  `git worktree list` 只剩主树（`G:/newcad dfb55a1 [master]`），worktree 已移除。

### 1. 五条本机验收命令（独立冷跑，`-j 1`）

环境与 target：

```text
PWD=/g/newcad
OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD
CARGO_TARGET_DIR=G:/newcad/target/t10b2-review-private     # 冷目录；两次构建后 1.9 GB
cargo 1.99.0 (5f94df478 2026-08-27) / rustc 1.99.0 (b940084d7 2026-09-28)
```

真实输出（摘关键行；完整原文在 `target/tmp/t10b2_review_cmd1.txt`、`t10b2_review_cmd5.txt` 与本次后台脚本输出）：

```text
===== CMD1: cargo build -j 1 -p aether-app --no-default-features =====
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2m 56s
CMD1_EXIT=0

===== CMD2: default feature tree has no cadrum =====
count=0 grep_exit=1
PURE_ANALYTIC_OK

===== CMD3: cargo tree -p aether-app, 默认 features, cadrum 计数 =====
count=0 grep_exit=1

===== CMD4: cargo tree -p aether-app --features occt, cadrum 计数 =====
count=1 grep_exit=0

===== CMD3b（审查者补充）: cargo tree --workspace, cadrum 计数 =====
count=1 grep_exit=0

===== CMD5: cargo build -j 1 -p aether-app --features occt =====
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4m 08s
CMD5_EXIT=0
```

与 `T10b2.log` 的核对（§2.2 + §2.3 的更正）：

| 门禁 | 实现者日志 | 我的独立实测 | 一致？ |
|---|---|---|---|
| CMD1 `build --no-default-features` | EXIT=0，2m57s | **EXIT=0，2m56s** | ✅ |
| CMD2 纯解析树断言 | `PURE_ANALYTIC_OK`，EXIT=0 | **同** | ✅ |
| CMD3 `build --features occt` | EXIT=0，4m21s | **EXIT=0，4m08s** | ✅ |
| CMD4 默认树 `grep -c cadrum` | count=0（§2.3 更正 exit=1） | **count=0 / exit=1** | ✅ |
| CMD5 occt 树 `grep -c cadrum` | count=1（§2.3 更正 exit=0） | **count=1 / exit=0** | ✅ |

说明：上表"CMDn"沿用实现者日志的编号（1=build no-default、2=纯解析断言、3=build occt、4=默认树计数、5=occt 树计数）；
我自己的复跑脚本编号略不同（3=默认树、4=occt 树、5=build occt、另加 3b=workspace 树），但命令内容与判定一一对应。
实现者 §2.2 的 `grep_exit=` 两行确实如它 §2.3 自述是捕获脚本标签写错（打印的是计数不是退出码）；
计数本身正确，§2.3 用单独命令补了权威 exit code（1/0），与我的实测一致。耗时差异（±1–13s）来自不同私有 target，
不是门禁差异。

### 2. 额外复核：T10b2 新增 `occt-check` job 的两条命令在当前 HEAD 的状态

T10b2 合并时声明"`cargo test -p aether-app --features occt` 在 T6.5 合并前会红"。T6.5 已在其后合并，
我用**当前树**跑了这两条 CI 命令（同一私有 target，`-j 1`）：

```text
===== CI-CMD1: cargo test -j 1 -p aether-kernel -p aether-kernel-occt --features occt =====
... 19 个带结果套件 ... CI_CMD1_EXIT=0（合计 128 passed / 0 failed；T10b2 时点日志是 124，之后 T6.5/T3b 又新增了 4 条测试）
===== CI-CMD2: cargo test -j 1 -p aether-app --features occt =====
... 13 个套件 ... CI_CMD2_EXIT=0（合计 58 passed / 0 failed；0 条 FAILED）
```

即：**构成新 job 的两条测试命令在当前 master 上全绿**。原 T10b2 时点的 2 个红点被 T6.5 用
`#![cfg(not(feature = "occt"))]` / `#[cfg(not(feature = "occt"))]` 门停（`git show 9939812 --
crates/aether-app/tests/capability_boundary_eval.rs crates/aether-app/tests/golden_cad_benchmarks.rs`），
不是删除断言、不是 `--skip`/`continue-on-error`。`T11.log` 门禁 4/5 也记录 `186 passed / 0 failed`、`25 passed / 0 failed`。
（此条是 Windows 实测；ubuntu runner 仍未验证，见"我无法判断的"。）

### 3. YAML / 结构 / 语法（机器校验，不是肉眼看缩进）

```text
$ python -c "import yaml,sys; d=yaml.safe_load(open('.github/workflows/ci.yml',encoding='utf-8')); ..."
python 3.12.10 | PyYAML 6.0.4
YAML_OK jobs= ['rust-check', 'occt-check', 'frontend-check', 'scripts-check']
PY_EXIT=0
TABS=0
Swatinem/rust-cache 出现次数=1
timeout-minutes: 17:90（rust-check） / 100:90（occt-check）
```

另外我写了独立的结构级 Python 比对（新旧 YAML 逐 step 对象比较，不引用实现者的脚本），31 项断言 **ALL: PASS**，
关键项：

```text
PASS rust-check: every old step object appears unchanged, in order | 位置 [0,1,2,8,9,10]
PASS rust-check: added exactly 5 steps | 6 -> 11
PASS rust-check: fmt / clippy / test 三条命令对象与旧版相等
PASS frontend-check / scripts-check: 与旧版对象相等
PASS occt-check: 8 steps；两条测试命令与任务书逐字一致
PASS 全文件无 continue-on-error
PASS 全文件无 --skip / --no-run / #[ignore] / allow_failure
PASS 全文件唯一的 `|| true` 是 grep -c 惯用法，紧跟 `test "${n}" -eq 0`
PASS cache key 含 occt 版本 + runner.os + runner.arch | occt-8_0_1_rev4-${{ runner.os }}-${{ runner.arch }}
PASS download 默认 URL 指向 occt-8_0_1_rev4 release asset；有 CADRUM_PREBUILT_URL 覆盖；--strip-components=1
PASS Export 步骤先校验 include/opencascade|inc，再 >> $GITHUB_ENV
PASS pin 校验（Cargo.toml 的 =0.9.2 + Cargo.lock 的 version = "0.9.2"）
```

20 个 `run:` step 逐个 `bash -n`：**全部 exit 0**（见"问题清单"第 2 条：日志自检只统计了 12 个）。

---

## ci.yml 改动核对（既有命令是否未变 / 是否有掩盖红灯的手法）

逐段核对 `git show 37b4f52 -- .github/workflows/ci.yml`（diff 只有 `+`，无 `-`）：

1. **既有 job 测试命令一字未变**。旧 `rust-check` 的 6 个 step
   （checkout / rust-toolchain / `Swatinem/rust-cache@v2` / fmt / clippy / test）作为**旧对象原顺序**出现在
   新 job 的第 0,1,2,8,9,10 位；三行命令仍是：
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace --no-fail-fast`

   `frontend-check`、`scripts-check` 两个 job 用 PyYAML 对象比较**完全相同**。
2. **没有重复加 `Swatinem/rust-cache`**：全文 1 处（第 30 行，改动前就有）；新增 `occt-check` 故意不加。
3. **OCCT 获取步骤**（`rust-check` 插入 5 步、`occt-check` 5 步，内容相同）：
   - cache key `occt-8_0_1_rev4-${{ runner.os }}-${{ runner.arch }}`：含 OCCT 版本 + OS + arch ✅；
   - cache miss 时的默认 URL：`https://github.com/lzpel/cadrum/releases/download/occt-8_0_1_rev4/occt-8_0_1_rev4-x86_64_unknown_linux_gnu.tar.xz`，
     指向 `occt-8_0_1_rev4`，且 asset 名与 cadrum 0.9.2 `build.rs` 的 `release_name()` 推法**一致**
     （我离线读了 `~/.cargo/registry/src/.../cadrum-0.9.2/build.rs`：`occt-{V8_0_1→8_0_1}_{rev4}-{TARGET 把 - 换 _}`，
     release tag 取第二个 `-` 之前；并 `rerun-if-env-changed=CADRUM_PREBUILT_URL`/`OCCT_ROOT`）；
   - `CADRUM_PREBUILT_URL` 覆盖分支存在（`url="${CADRUM_PREBUILT_URL:-<默认>}"`），支持 .tar.xz/.tar.gz/.tgz，
     其他后缀显式 `::error::` + `exit 1`（不静默）；
   - `tar … --strip-components=1`（该 asset 只有一个顶层目录，见下）；
   - `Export OCCT_ROOT` 先 `test -d include/opencascade -o -d inc`（与 cadrum `find_occt_whitelist` 的候选一致），
     再 `echo "OCCT_ROOT=…" >> "$GITHUB_ENV"` ✅。
4. **`timeout-minutes: 90` 真的加上了**：`rust-check` 第 17 行、`occt-check` 第 100 行（两个 job 都有）。
5. **cadrum pin 校验是真的**：两个 job 都有同一步，两条命令
   `grep -Fq 'cadrum = { version = "=0.9.2"' crates/aether-kernel-occt/Cargo.toml` 与
   `grep -A 1 'name = "cadrum"' Cargo.lock | grep -Fq 'version = "0.9.2"'`；我在本机原样跑两条，均 EXIT=0
   （Cargo.toml 实为 `cadrum = { version = "=0.9.2", optional = true }`；Cargo.lock 有 `name = "cadrum"` + `version = "0.9.2"`）。
6. **新增 `occt-check` job 跑什么**：8 个 step；实际测试命令只有两条，与任务书逐字一致：
   `cargo test -j 1 -p aether-kernel -p aether-kernel-occt --features occt`、
   `cargo test -j 1 -p aether-app --features occt`。
   **没有** `continue-on-error`、没有 `--skip`、没有 `--no-run`、没有 `|| true`（除了纯解析断言里那个必须的
   `grep -c … || true` 惯用法，且紧跟严格 `test "${n}" -eq 0`，不构成掩盖）。
7. **实现者声明的偏离（默认 `rust-check` 也拿 OCCT）——独立判断：必要，且是正确的**。
   证据链：
   - `crates/aether-kernel-occt/Cargo.toml`：`[features] default = ["occt"]`，`occt = ["dep:cadrum"]`；
   - 根 `Cargo.toml` 的 `members` 含 `crates/aether-kernel-occt`；
   - 我实测 `cargo tree --workspace | grep -c cadrum` = **1**（CMD3b 输出），即默认 job 的
     `cargo clippy --workspace` / `cargo test --workspace` 本来就会构建 cadrum → 跑 cadrum `build.rs`；
   - 若不预置 `OCCT_ROOT`，每次冷跑都会由 build.rs 从 GitHub 下载 + 解压（契约 **D13.2** 明确不允许"指望每次从 GitHub 拉"）；
   - 保留三条既有命令"一字未变"是硬约束，因此**只能**在默认 job 里补 OCCT 获取；没有其它不违反约束的方案。
   该偏离也确有证据标注（`T10b2.log` §7、§9），不是偷偷改行为。

---

## 未验证项是否如实声明

**如实声明，没有把"本机核对"写成"CI 已跑通"。**

- `T10b2.log` §0 #6、§8 #1 明确："**CI 从未实跑**"、本机是 Windows 不是 ubuntu-runner、"所有'CI 会怎样'都是设计与静态核对"；
  全文搜"CI 已跑通 / CI 通过"只命中 **§0 那句否定声明本身**（第 14 行）。`docs/evidence/` 里没有任何 CI 运行记录。
- 新 workflow 的 Linux 注释也写明：`the Linux archive itself is NOT exercised by the local (Windows-only) verification`（ci.yml:104-106）。
- `T10b2.log` §8 逐条列了未验证项：ubuntu 上 cadrum C++ 编译/静态链接/cargo test、cache 命中与回源两条路径、
  `timeout-minutes: 90` 是否够、GitHub Actions 语义、cache 配额、`CADRUM_PREBUILT_URL` 分支只做了 `bash -n`。
- 关于实现者声称"已实测下载 Linux asset：21,748,928 B、sha256 与 GitHub API 一致、tar 布局 OK"——**这条我可以独立复核大部分**：
  - 本机留有原包 `target/tmp/linux-occt.tar.xz`（`Dec 5 02:56`）：`wc -c` = **21,748,928**；
    `sha256sum` = `93ab160564adf0c2716a78d6c86053725c31df8a9b0117a69a673bdda953e406`，与日志 §6 记录逐字节一致；
  - 我从**当前 GitHub 官方 release URL 重新下载**了一份：**21,748,928 B、同一 sha256**；
    `curl -sSLI` 显示 302→200、`Content-Length: 21748928`。这证明"下载字节数/sha256 是资产真值"这一半；
  - tar 结构独立核对：顶层唯一目录 `occt-8_0_1_rev4-x86_64_unknown_linux_gnu`；
    `include/opencascade/` 条目 **7135**；`lib/*.a` **20** 个；根下 `OCCT-8_0_1/`；
    `share/doc/opencascade/LICENSE_LGPL_21.txt` + `OCCT_LGPL_EXCEPTION.txt` —— 全部与日志 §6 一致，
    且满足 cadrum `find_occt_whitelist` 的 5 个必要条件；
  - **"与 GitHub Release API 记录一致"这半句我无法复现**：`api.github.com` 从本机返回 **HTTP 403（API rate limit）**。
    不过重新从官方 release URL 下载得到同一 sha256，已经等价于"这是该官方资产的真 hash"；
    且实现者原文只主张"asset 身份核对"，没有写成"CI 已跑通"（§6 末尾明确"不证明 Linux 静态库能编译链接、更不证明测试能跑"）。
- 此外我抽查了日志与实现者原始抓取文件的一致性（防拼贴/编造）：
  - §2.2 整块 = `target/tmp/t10b2_raw.txt` 的逐字内容（我做的差异比较只差 markdown 闭合围栏的位置）；
  - §3.1 的 38 行（含 `EXIT=0`）全部逐行存在于 `t10b2_ci_tests.txt`；§3.2 的 29 行也全部能在原始抓取里找到；
  - §5.2 输出 = `ci_yaml_check.txt` 全文逐字一致；§6 输出 = `t10b2_linux_asset.txt` 全文逐字一致；
  - 5 条命令的 `EXIT=` 行都在日志里，且 `t10b2_raw.txt` 里确有 `EXIT=0`×3（CMD1/CMD2/CMD3）与 CMD4/CMD5 的 count。

---

## 问题清单

> 全部为 P4/可选硬化，**不构成 CHANGES_REQUIRED**；没有发现任何放宽断言、掩盖红灯、越界改动或伪造实测值。

1. **[P4] `T10b2.log` 有 2 处 markdown 围栏写坏**：第 317 行在 `===== DONE =====` 后面直接跟了三个反引号，
   第 331 行同理（`EXIT=0` 后）—— 闭合围栏没有单独成行。作为纯文本证据内容无误，但按 Markdown 渲染时
   §2.2/§2.3/§3 会被吞进代码块。建议把闭合围栏移到单独一行（内容无需改）。
2. **[P4] `T10b2.log:675` 自检输出"全 workflow run 块数: 12"与实际不符**：全 workflow 实际有 **20** 个 `run:` step
   （rust-check 7 + occt-check 5 + frontend-check 5 + scripts-check 3；12 只是两个 Rust job 的和）。
   我逐块 `bash -n` 20/20 通过，所以结论不受影响；建议把措辞改成"两个 Rust job 的 run 块数: 12"或补全计数。
3. **[P4] `CADRUM_PREBUILT_URL` 覆盖只有"脚本级"支持**：workflow 没有 `env: CADRUM_PREBUILT_URL: ${{ vars.CADRUM_PREBUILT_URL }}`
   之类的映射，GitHub 仓库变量不会自动进 shell；要让镜像覆盖生效必须改 YAML 或在环境里额外注入。
   默认直连官方 release URL 可用（已实测 200 + 21,748,928 B），所以不算功能阻断；若"内部镜像覆盖"是必须交付项，
   补一行 `env:` 映射即可。
4. **[P4] CI 下载不校验摘要**：`curl --fail` 只挡 HTTP 错误，坏包/截断包要到 `tar`/链接阶段才暴露。
   建议加 `sha256sum -c`（`93ab1605…` 这个值已经在证据里，可直接 pin）。
5. **[P4] cache key 不含 asset 名/镜像身份**：只含 `occt-8_0_1_rev4` + OS/arch。若 `CADRUM_PREBUILT_URL`
   指向同 rev 的另一份构建，旧缓存可能被静默复用。可选：把 `${OCCT_ASSET}` 拼进 key。
6. **[说明，不是缺陷] T10b2 合并时点的 `occt-check` app 命令确实是红的**：2 个 pre-existing 失败（T6.5 归属）。
   实现者**没有掩盖**，在 `T10b2.log` §3.3/§8 #6 明写"T6.5 合并前会红"，并给出"等 T6.5 / 暂时注释 / 不掩盖"三选项。
   T6.5 随后合并并用 `cfg(not(feature="occt"))` 门停解决；我在当前树实测两条 CI 命令 `128/0`、`58/0` 全绿。
   若 CI 当时真的被 remote 触发，会有一段短暂红灯窗口——考虑到本仓库当前没有 remote、T6.5 属同波次任务，可接受。
7. **[说明，不是缺陷] `occt-check` 没跑 `-p aether-mcp --features occt`**：任务书只要求"一个 `--features occt` 的 job"，
   实现者按 T6.5 归属显式不做（日志 §3.3/§8 #9）。当前 HEAD 该套件已绿（`T11.log` 门禁 5 = 25 passed），
   将来可考虑加上以扩展覆盖；不属于 T10b2 的缺陷。

---

## 我无法判断的

1. **ubuntu-latest 上 Linux 预编译 OCCT 能否真的编译/静态链接/跑测试**：本机是 Windows/MSVC，我只核对了 asset 身份与目录结构
   （见上），无法验证 g++/glibc/libstdc++ 组合。`T10b2.log` §8 #2 也如实列为未验证。
2. **`actions/cache` 的真实行为**：cache miss 下载+解压+save 的耗时、命中后 restore、两个 job 同 key 并发"先到先建、后到命中"、
   233 MB 是否触发配额/淘汰——本仓库**没有 git remote**，workflow 从未在 GitHub 上运行过（§8 #1/#3/#10）。
3. **`timeout-minutes: 90` 是否够**：ubuntu 冷跑 cadrum C++ 编译 + 两个 job 的 Rust 编译/测试无法在本机测（§8 #4）。
4. **GitHub Actions/action 语义**：`dtolnay/rust-toolchain@stable` + `toolchain: 1.99.0` 在 runner 上是否可解析、
   `actions/cache@v4` 的 `path` 用 `${{ github.workspace }}` 表达式、`if: steps…outputs.cache-hit != 'true'` 等
   都是静态写对但未运行（§8 #5）；本机无 actionlint/node，我只能做到 PyYAML 解析 + `bash -n`。
5. **ubuntu 上 `cargo clippy --workspace --all-targets -- -D warnings` 是否 0 warning**：只有 Windows 证据
   （`T11.log` 门禁 2 EXIT=0）；该命令本身未被 T10b2 修改，Linux 目标相关 warning 属既有风险。
6. **"与 GitHub Release API 记录一致"的 API 侧原文**：API 403 rate limit，未取到（但见上：官方 URL 重新下载的
   sha256 与记录一致，已实质佐证）。
7. `T10b2.log` §2.2 的 capture 脚本当时用的 worktree 已被移除，我无法在其当时目录重放；但原始抓取文件与日志逐字对应，
   且我在当前树复跑得到同样的 exit code/计数。

---

## 给 Lead 的一段话

**PASS。** 最关键的一条理由：这是"CI/构建"类任务里最容易被糊弄的一类，但它的核心承诺全部经得起独立复跑——
`ci.yml` 是 **135 行纯插入、0 删除**，既有 `fmt/clippy/test` 三行命令逐字节未动、`Swatinem/rust-cache` 仍只有 1 处，
没有 `continue-on-error`/`--skip`/`#[ignore]` 掩盖红灯；OCCT 获取的 cache key（版本+OS+arch）、回源 URL（`occt-8_0_1_rev4`
的 Linux asset，与 cadrum 0.9.2 `build.rs` 的命名/URL 规则一致）、`CADRUM_PREBUILT_URL` 分支、`OCCT_ROOT` 写入
`$GITHUB_ENV`、`timeout-minutes: 90`、cadrum `=0.9.2` pin 校验都真实存在且我逐条验证通过；5 条本机验收命令我在冷私有 target
（`G:/newcad/target/t10b2-review-private`）复跑，exit code 与 cadrum 计数与 `T10b2.log` 完全一致；Linux asset 我甚至
从官方 URL 重新下载复得同一 21,748,928 B / 同一 sha256，并独立核对了 tar 布局（7135 个 include 条目、20 个静态库、
LICENSE/EXCEPTION 齐全）；而"CI 从未实跑""Linux 链接/测试未验证""90 min 未验证"都写在日志 §8 与 workflow 注释里，
没有一处把本机核对写成 CI 跑通。唯一需要 Lead 知道的事项：合并时点的 `occt-check` app 测试确实预置红（T6.5 归属，
已被实现者如实披露、未掩盖），T6.5 随后门停解决，我在当前 HEAD 实跑两条 CI 命令为 128 passed/0 failed 与 58 passed/0 failed。
其余只有 P4 级排版/计数/硬化建议，不影响 PASS。
