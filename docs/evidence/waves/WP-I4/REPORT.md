# WP-I4 报告：CI/ubuntu（M23）

- 日期：2026-12-06
- worktree：`G:\newcad\.worktrees\WP-I4`（分支 `task/WP-I4`）
- 基线：master @ `5a64300`（本地 `git remote -v` 为空；本 WP 未推送、未创建仓库）
- 判据：`ci_ubuntu_green` = **在 Ubuntu 上实际执行 ci.yml rust-check 的三条命令（fmt / clippy / default 测试）全绿**（含 Windows 侧回归确认）
- **结论：达成。** Lead 裁决 **D-021（方案 D，平台感知 fixture；见 `docs/evidence/waves/LEAD_DECISIONS.md`）已执行**：baseline fixture 为每个零件在 Windows 记录值之外新增 Linux 实测值，各平台与**自己的记录**比，容差仍为 **1e-7（未放宽）**；WSL 复跑 `cargo test --workspace --no-fail-fast -j 2` = **262/262 passed, exit 0**，Windows 同测试 = **1 passed, exit 0**。
- **独立审查**：`docs/evidence/waves/WP-I4/REVIEW.md`（无项目历史记忆的审查代理）判「有条件可信，技术层 0 阻塞」；其 3 条记账前置 + P2 已按 D-021 全部处理（§5.1）：`baseline_changes/ledger.jsonl` 已追加 WP-I4 行、`proven_red.json` 已补、fixture 顶层 `captured_from`/`note` 已恢复。
- **诚实边界：****GitHub Actions 托管运行 = UNVERIFIED**（无远端，未授权推送，从未运行）；**frontend-check = UNVERIFIED**（WSL 无 node/pnpm）。
- 证据：`docs/evidence/waves/WP-I4/ubuntu_run.log`（合并总日志）+ `raw/`（各命令原始日志）

---

## 1. 做了什么（逐条对应任务书动作 + Lead 裁决）

| # | 动作 | 结果 |
|---|---|---|
| 1 | 侦察 WSL Ubuntu | `wsl.exe -l -v` 有 `Ubuntu`（26.04）与 `Ubuntu-24.04`；**选 24.04**（与 ci.yml 要钉的 `ubuntu-24.04` runner 镜像一致）。Ubuntu 24.04.4 LTS / kernel 6.6.87.2-microsoft-standard-WSL2 / x86_64 / 4 vCPU / RAM 7 GiB。初查无 rustc/cargo、无 gcc/make/cmake、无 node/pnpm |
| 2 | 在 WSL 内装 Rust 工具链 | `rustup-init -y --profile minimal` → `rustc 1.99.0 (b940084d7 2026-09-28)`、`cargo 1.99.0 (5f94df478 2026-08-27)`（与 ci.yml `toolchain: 1.99.0` 一致）；另装 `build-essential`（gcc 13.3.0 / make 4.3）与 `cmake 3.28.3`（aws-lc-sys 构建需要） |
| 3 | 源码复制进 WSL 并跑三条命令 | `tar --exclude=target --exclude=.git --exclude=.worktrees` → `/root/aether-i4`（源码约 19 MB）。**首次实跑**：fmt **exit 0**、clippy **exit 0**（10/10 crate）、default 测试 **exit 101**（262 个：**261 passed / 1 failed**，见 §2.3 历史） |
| 4 | OCCT 特性在 Linux | **推翻任务书「Linux 没有资产」的前提（但不是假装通过）**：ci.yml 钉住的 Linux 预编译资产可下载，`21,748,928 B`、sha256 `93ab1605…e406` 与 ci.yml 的 `OCCT_ASSET_SHA256` 逐字节一致；解压 231 MB、`include/opencascade` 7,134 个头文件；`OCCT_ROOT` 后 `cargo test -p aether-kernel -p aether-kernel-occt --features occt` **135/135 passed**；`-p aether-app --features occt` 复跑 **62/62 passed**（§3） |
| 5 | 修 `.github/workflows/ci.yml` | ① 顶部「可验证性说明」（无 remote → 托管运行 UNVERIFIED、本机实测数字、平台 fixture 说明与重采集命令）；② 4 个 job `runs-on: ubuntu-latest` → **`ubuntu-24.04`**（钉到实测镜像）；③ rust-check 新增**冻结测试名台账**步（当前实测默认 **262** 个测试名）；④ occt-check 新增对应台账步（当前实测 OCCT **197** 个测试名）；⑤ 更新「Linux 资产未实跑」过时注释。**fmt/clippy/test 三条命令一字未改**。校验：PyYAML OK、22 个 `run:` 块 `bash -n` 全过、0 tab；两个新台账步在 Linux 实跑 `missing=0` |
| 6 | Lead 裁决 D-021：平台感知 baseline fixture | 修改 `crates/aether-app/tests/fixtures/spec_baseline_volumes.json`（82 个零件各新增 `volume_mm3_linux`，保留原 Windows `volume_mm3`；新增 `platforms` 来源说明）与 `crates/aether-app/tests/spec_parameterization_eval.rs`（按 `target_os` 选择本平台记录；**容差仍 1e-7**；旧格式 fixture 缺平台记录 → **WARN + 回退**，不静默；新增 `AETHER_SPEC_BASELINE_DUMP=<path>` 可复现采集钩子）。验证：WSL default 套件 **262/262 passed exit 0**；Windows 同测试 **1 passed exit 0**；旧 fixture 回退 **WARN + 仍红**（预期），详见 §2.4 |

> 注：`team_task_list` 中没有主题含 `WP-I4` 的 task（板面为其他 WP），按任务书「没有就跳过」处理，未碰共享任务板。

---

## 2. 判据实测（`ci_ubuntu_green`）

### 2.1 环境

```text
wsl.exe -d Ubuntu-24.04 -- bash -lc "uname -a; lsb_release -a; ..."
Linux 6.6.87.2-microsoft-standard-WSL2 #1 SMP PREEMPT_DYNAMIC ... x86_64 GNU/Linux
Ubuntu 24.04.4 LTS (Noble Numbat)          # 与 ubuntu-24.04 GitHub runner 发行版一致
rustc 1.99.0 (b940084d7 2026-09-28)        # 与 ci.yml toolchain: 1.99.0 一致
cargo 1.99.0 (5f94df478 2026-08-27)
cc/gcc 13.3.0, GNU Make 4.3, cmake 3.28.3, python 3.12.3, 4 vCPU / 7 GiB
OCCT_ROOT=/root/occt-cache（Linux 预编译 OCCT 8.0.1 rev4，231 MB）
```

源码：`/root/aether-i4`（由 `G:/newcad/.worktrees/WP-I4` @ `5a64300` 复制，排除 `target/ .git/ .worktrees/`）。

> 时间戳说明：本次实测钉在分支基线 `5a64300`。执行期间 master 被其他 WP 合并推进（观测到 `dca095a`，含 WP-K3/WP-S10），`git merge-tree` 显示**0 冲突**（本分支只改 ci.yml + 测试/fixture + evidence，未被这些合并触及）。合并到新 master 后应重跑三条命令取新计数；新增的「冻结台账」步保证测试名只增不减（缺失=0）。

### 2.2 最终态三条命令（ci.yml rust-check 原文命令；`-j 2` 为任务书允许）

| 门 | 命令 | exit | 结果 |
|---|---|---|---|
| fmt | `cargo fmt --all -- --check` | **0** | 无格式差异 |
| clippy | `cargo clippy --workspace --all-targets -- -D warnings` | **0** | 10/10 workspace crate，`-D warnings` |
| default 测试 | `cargo test --workspace --no-fail-fast -j 2` | **0** | **262 tests：262 passed / 0 failed** |

`ci_ubuntu_green` 判定：**达成（Ubuntu 侧绿色）**。补充：

- Windows 侧回归（同 HEAD，worktree + 既有 `target/` 构建）：`cargo test -j 1 -p aether-app --test spec_parameterization_eval default_specs_reproduce_the_recorded_baseline_assemblies -- --nocapture` → **`1 passed; 0 failed`，exit 0（59.72 s）**。
- occt-check job：kernel+occt crate **135/135 passed**（127 s，exit 0）；app `--features occt` **62/62 passed**（80 s，exit 0）。
- scripts-check job：py_compile exit 0；unittest **51 tests OK**；Quit grep OK；job exit 0。
- 测试名台账：default **262**（冻结 241，缺失 **0**，新增 21）；OCCT **197**（冻结 188，缺失 **0**，新增 9）。

### 2.3 首次实跑暴露的失败（历史记录，已由 D-021 消解）

首轮 Linux 实跑（平台 fixture 修正前）：`cargo test --workspace --no-fail-fast -j 2` → exit 101，262 个测试 **261 passed / 1 failed**，失败原文：

```text
thread 'default_specs_reproduce_the_recorded_baseline_assemblies' panicked at
crates/aether-app/tests/spec_parameterization_eval.rs:441:5:
T12.2 default-value drift: 1 part(s)/attribute(s) moved away from the pre-change baseline:
  porsche911/02_Front_Bumper_Apron.stp: volume drifted -9.500983e0 mm^3
  (|dV|/V=9.870e-7 > 1.0e-7); baseline 9626054.894667 vs rebuilt 9626045.393683
```

定性证据（全部可复跑）：

1. **Linux 确定性**：三次运行（全 workspace / 单测 / `RAYON_NUM_THREADS=1`）都得到同一数值 `9626045.393683`，漂移恒为 `-9.500983 mm³`；
2. **Windows 同 HEAD 通过**（48.39 s，`report_baseline_volumes` 值不变）；
3. 测试与 fixture 来自 `0130984`（Phase 9-14，T12.2），当前轮未改过；
4. 差异量级 9.87e-7，来源为**跨平台浮点行为**（libm 实现 / 精确体积积分的求和顺序），不是参数化或 T-DETERMINISM 覆盖的内核分支；真实默认值回归会带来 ≥1e-3 量级的体积变化。

### 2.4 Lead 裁决 D-021：平台感知 fixture（记录差异，不放宽容差）

**结构变更**（`crates/aether-app/tests/fixtures/spec_baseline_volumes.json`，82 个零件全覆盖）：

```json
{
  "platforms": {
    "volume_mm3": "canonical T12.2 capture, recorded on Windows …; compared on Windows only",
    "volume_mm3_linux": "recorded on Linux (Ubuntu 24.04.4 LTS, WSL2, rustc 1.99.0) by WP-I4/M23 …; compared on Linux only at the same 1e-7 relative tolerance …"
  },
  "assemblies": {
    "porsche911": { "parts": {
      "02_Front_Bumper_Apron.stp": {
        "is_watertight": true,
        "volume_mm3": 9626054.894666523,        // Windows 原记录（逐字节保留）
        "volume_mm3_linux": 9626045.393683…     // Linux 实测（新增）
      } } }
  }
}
```

**判定逻辑**（`spec_parameterization_eval.rs`）：`volume_record_key()` 按 `target_os` 选本平台记录（Windows → `volume_mm3`，Linux → `volume_mm3_linux`），比较用**同一** `SPEC_DRIFT_REL_TOL = 1e-7`；其它平台或无平台记录时**回退到 `volume_mm3` 并打印一次 WARNING**（不静默）。新增 `AETHER_SPEC_BASELINE_DUMP=<path>`：在最终断言前把本平台实测值写成 JSON，供以后重采集（命令写在测试注释和 ci.yml 注释里）。

**为什么是「记录差异」而不是「放宽标准」**：

- 容差常量 `SPEC_DRIFT_REL_TOL = 1e-7` **一行未改**（`git diff` 可证）；没加 per-part 例外、没 skip/ignore 任何测试；
- 差异不是被"覆盖"而是被**显式写入** fixture 并带来源说明：Linux 全 82 件中只有 1 件超过 1e-7（9.870e-7），其余最大 2.624e-9；Windows 重测与 canonical 最大差 3.996e-10；
- 若某平台没有记录，行为等同旧版（与 canonical 比 1e-7）且**发出 WARNING**——旧 CI/旧平台不会被放宽、也不会静默；
- 两道平台门都不放水：Windows 仍按 Windows 记录 1e-7，Linux 按 Linux 记录 1e-7；任何真实几何变化在任何平台都会超 1e-7。

**验证矩阵**：

| 场景 | 结果 | 证据 |
|---|---|---|
| Linux + 新 fixture（含 82 条 Linux 记录） | **262/262 passed, exit 0** | `raw/test_after_fix.log`、`raw/post_fix_summary.txt` |
| Windows（同 HEAD）+ 新 fixture | **1 passed, exit 0**（59.72 s） | `raw/windows_after_fix.log` |
| Linux + **旧格式** fixture（无 Linux 记录） | **exit 101（预期红）+ WARNING 一次 + 回退到 canonical** | `raw/fallback_old_fixture.log`（含完整 WARNING 文本） |
| Linux 平台值采集可复现 | `AETHER_SPEC_BASELINE_DUMP` 两次采集值一致（3 次运行恒定） | `raw/linux_observed.json`、`raw/windows_observed.json` |
| 断言/容差变更 | **0 处容差改动；0 删除/跳过测试** | `git diff`（仅新增平台记录选择与 dump 钩子） |

**D-021 P2（fixture 顶层元数据）**：首版平台记录合并脚本按 `{platforms, assemblies}` 整体重建 JSON，**误删**了原文件 `assemblies` 之后的两个顶层字段 `captured_from` / `note`（82 条 `volume_mm3` 本身逐字节未变，测试也不读这两字段，但「只增不改」的表述因此不完整）。审查 ④ P2-4 与 D-021「fixture 顶层 captured_from/note 被删属不当，必须恢复或补记」要求恢复：现以**文本插入方式**（只加不改）恢复——`captured_from` 原文逐字恢复，`note` 原文保留并追加一句说明 `platforms{}` 的平台记录语义（"per-OS volume_mm3_linux ... same SPEC_DRIFT_REL_TOL"）；恢复后顶层键 = `platforms / assemblies / captured_from / note`，82 条 canonical `volume_mm3` 与 82 条 `volume_mm3_linux` 均未变。

---

## 3. OCCT 特性在 Linux：结论

**前提修正**：任务书假设「本机只有 Windows 预编译 OCCT，Linux 没有 → 本轮不可验证」。实测**不成立**：ci.yml 钉住的 Linux 预编译资产本次在 WSL 内按 ci.yml 步骤实际取得并使用（不是"假装通过"）。

| 步骤 | 实测 | 证据 |
|---|---|---|
| 下载 | `21,748,928 B`，来自 `https://github.com/lzpel/cadrum/releases/download/occt-8_0_1_rev4/occt-8_0_1_rev4-x86_64_unknown_linux_gnu.tar.xz` | `raw/occt_setup.log` |
| 摘要校验 | `sha256sum -c` → OK，sha256 = `93ab160564adf0c2716a78d6c86053725c31df8a9b0117a69a673bdda953e406`（与 ci.yml `OCCT_ASSET_SHA256` 一致） | 同上 |
| 解压 | `--strip-components=1` → `OCCT-8_0_1/ include/ lib/ share/`，231 MB，`include/opencascade` 7,134 项 | 同上 |
| 链接/构建 | `OCCT_ROOT=/root/occt-cache`，cadrum 0.9.2 正常编译链接（`Checking aether-kernel-occt … Finished 36.84s`） | `raw/clippy.log` |
| occt 套件 step 1 | `cargo test -j 1 -p aether-kernel -p aether-kernel-occt --features occt` → **135 passed / 0 failed**，127 s，exit 0 | `raw/occt_kernel_tests.log` |
| occt 套件 step 2 | `cargo test -j 1 -p aether-app --features occt`（修正后）→ **62 passed / 0 failed**，80 s，exit 0 | `raw/occt_app_after_fix.log` |
| 纯解析默认树断言 | `cargo tree -p aether-app --no-default-features` 中 `cadrum` 出现次数 = **0**（ci.yml 断言通过） | `raw/summary_occt.txt` |
| cadrum 钉版断言 | Cargo.toml / Cargo.lock 两条 `grep -Fq` 均 exit 0 | 同上 |

**结论**：Linux OCCT 资产**已验证可用**（下载→摘要→解压→链接→occt 套件全绿）；ci.yml 的 occt-check job 保留为无条件作业（资产缺失时 `curl --fail` + 固定 sha256 会显式失败，不静默跳过）。

---

## 4. 改动面与平台相关发现

### 4.1 改动清单（本分支 3 个文件域）

| 文件 | 改动 | 说明 |
|---|---|---|
| `.github/workflows/ci.yml` | +约 60 / −6 | 见 §4.2 |
| `crates/aether-app/tests/spec_parameterization_eval.rs` | 平台记录选择 + WARN 回退 + `AETHER_SPEC_BASELINE_DUMP` 钩子（**无断言/容差改动**） | Lead 裁决 D-021 授权；§2.4 |
| `crates/aether-app/tests/fixtures/spec_baseline_volumes.json` | 82 件各新增 `volume_mm3_linux`，原 `volume_mm3` 逐字节保留；新增 `platforms` 说明；顶层 `captured_from`/`note` 被首版脚本误删后已恢复（P2） | Lead 裁决 D-021 授权；§2.4 |
| `docs/evidence/waves/WP-I4/**` | 新增 | 本报告 + `ubuntu_run.log` + `raw/` + `ci_yml.diff` |

未碰契约（`aether-contracts` / `T15.0b_contract.md`）、未改 Gate-S 基线、未提交 master。

### 4.2 ci.yml diff 说明（逐条）

1. **顶部「可验证性说明」注释（新增）**：无 remote → **GitHub Actions 托管运行 UNVERIFIED（不是绿色）**；本机 WSL 实测数字（default 262/262、occt kernel 135/135、occt app 62/62、scripts 51）；平台 fixture 机制与重采集命令；frontend-check UNVERIFIED。
2. **`runs-on: ubuntu-latest` → `runs-on: ubuntu-24.04`（4 个 job）**：把 runner 钉到**本次实测的镜像**，避免 `ubuntu-latest` 随 GitHub 迁移而让验证结论悄悄失效。这是对 ubuntu 作业唯一的行为性改动。
3. **rust-check 新增 `Assert the default test-name ledger has no regressions`**：按 Lead 门禁规则（V3 §8：冻结测试名只增不减，`docs/evidence/waves/W0/test_names_default.txt` 241 条）用 `cargo test --workspace -- --list` 对照；注释写明当前实测 **262** 个名字。`LC_ALL=C` + `tr -d '\r'` 兼容 ASCII 排序与 CRLF checkout。实跑：`OK: 262 default-suite tests, 0 of the 241 frozen names missing`。
4. **occt-check 新增 `Assert the OCCT test-name ledger has no regressions`**：同上，台账 188 条，当前实测 **197** 个名字。实跑：`OK: 197 OCCT tests, 0 of the 188 frozen names missing`。
5. **occt-check 过时注释更新**：原注释「Linux archive itself is NOT exercised by the local (Windows-only) verification」已不成立，改为指到 `docs/evidence/waves/WP-I4/raw/occt_setup.log`。
6. **未改**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --no-fail-fast` 三条命令与本地实测完全一致；OCCT 下载/校验/缓存步骤未动。

静态验证：PyYAML 6.0.4 解析 OK（4 job、push/pull_request 触发）；`git merge master`（4dcf2a3）后 23 个 `run:` 块 `bash -n` 全通过、0 tab（其中 master 新增的 WP-S13 `docs_consistency_gate` 步原样保留）；合并后 `git diff master -- ci.yml` = **+65/−6**。

### 4.3 平台相关发现（处置状态）

| ID | 发现 | 状态 |
|---|---|---|
| D-I4-1 | T12.2 体积门在 Linux 上有 1 件超出 1e-7（9.87e-7）：porsche911/02_Front_Bumper_Apron | **已按 Lead 裁决 D-021 处置**：fixture 增平台记录、容差不变、旧格式回退 WARN；两平台全绿（§2.4） |
| D-I4-2 | GitHub `ubuntu-24.04` runner 自带 gcc/cmake；本机 WSL 是裸基础镜像，需自装 `build-essential cmake`（aws-lc-sys 等） | 本地一次性准备，不改仓库 |
| D-I4-3 | `docs/evidence/waves/W0/test_names_*.txt` 在 Windows 工作树是 CRLF、Linux checkout 是 LF | 新台账步已 `tr -d '\r'` 兼容；直接 `comm` 会因 CR 全部误报（已修正） |
| D-I4-4 | frontend-check（Node 20 + pnpm 11.28.5） | **UNVERIFIED**：WSL 无 node/npm/pnpm；超出 `ci_ubuntu_green` 判据，未安装 |
| D-I4-5 | GitHub Actions 托管运行 | **UNVERIFIED**：`git remote -v` 为空且 Lead 未授权推送/建仓库 → 按"不可行"处理 |

---

## 5. 判据自检与未验证项

### 5.1 完成判据

| 判据 | 状态 | 证据 |
|---|---|---|
| WSL 侦察记录（发行版/内核/工具链） | ✅ | `ubuntu_run.log` §1、`raw/ubuntu_env.txt` |
| `ci_ubuntu_green`：fmt+clippy+default 测试全绿 | ✅ **达成** | fmt exit 0；clippy exit 0；`cargo test --workspace --no-fail-fast -j 2` **exit 0，262/262**（`raw/test_after_fix.log`、`raw/post_fix_summary.txt`）；Windows 同测试 **1 passed exit 0**（`raw/windows_after_fix.log`） |
| ci.yml diff 说明 | ✅ | §4.2、`ci_yml.diff` |
| 不可行项的"带证据不可行结论 + 替代方案" | ✅ | §4.3 D-I4-4 / D-I4-5 |
| Lead 裁决 D-021 落实（平台感知 fixture，容差不变） | ✅ | §2.4（含旧格式回退 WARN 证据 `raw/fallback_old_fixture.log`） |
| D-021 记账：ledger 追加 + 结构化 proven-red | ✅ | `docs/evidence/baseline_changes/ledger.jsonl`（追加 1 条 WP-I4，16 行处，全部行 JSON 可解析）；`proven_red.json`（R1 首跑全量红 / R2 强制 canonical 旧格式红 + WARN；附审查 ③ 的 S2/S3/S4/P/S5 独立复证） |

### 5.2 未验证项（如实记录，不标绿）

0. **合并后状态（D-021 审查要求）**：两次 `git merge master`——先 `4dcf2a3`（含 K6/S2/K1/S13/0.3，无冲突，tip `1f72570`），随后 master 前移到 `30b9899` 时唯一冲突是 **append-only 的 `ledger.jsonl`**（双方各自追加行），已按「保留双方追加行」解决（master 行 + 本分支 WP-I4 行 = 17 行、1 条 WP-I4），合并 tip **`a8117d0`**，`git merge-tree` 对 `30b9899` **0 冲突**。按审查指令 **WSL 全量套件不重跑**（§2 的 262/262 等数字对应分支 base `5a64300`）。合并后 Windows 侧 `cargo test -p aether-app --test spec_parameterization_eval`：第一次合并后 **9 passed / 0 failed, exit 0（45.85 s）**（`raw/windows_after_merge.log`）、第二次合并后 **9 passed / 0 failed, exit 0（45.64 s）**（`raw/windows_after_merge2.log`）；两次合并的 python 侧 scripts-check 在 Linux 重跑均绿：py_compile exit 0、WP-S13 `docs_consistency_gate` **PASS**、unittest **OK**、Quit grep OK（`raw/scripts_after_merge.log`、`raw/scripts_after_merge2.log`）。最终合并后的计数以 Lead 门禁为准。
1. **GitHub Actions 托管运行 = UNVERIFIED**：仓库无 remote，本 WP 未推送/未建仓库；本报告与 ci.yml 注释均按 UNVERIFIED 表述。将来有 remote 时直接 push 即可复用该 workflow（runner 已钉 `ubuntu-24.04`）。
2. **frontend-check = UNVERIFIED**：WSL 无 node/npm/pnpm；安装 Node 20 + pnpm 会引入额外网络/版本风险且超出 `ci_ubuntu_green` 判据。替代：有 remote 后由 ubuntu job 实跑，或独立 WP 在 WSL 装 Node 20 + corepack 后验证。
3. **Windows 全量套件未重跑**：本 WP 只按要求重跑了那条曾失败的测试（green）；Windows 全量 262 的结论来自 Lead 既有门禁流程（`tools/lead_gate/gates.sh`），不在本 WP 证据内。
4. **master 已前移**：本报告数字对应分支基线 `5a64300`；合并后应重跑取新计数（冻结台账步保证测试名只增不减）。

### 5.3 交付物清单

```text
.github/workflows/ci.yml                                  # +约 60/-6（§4.2）
crates/aether-app/tests/spec_parameterization_eval.rs     # 平台记录选择/WARN/DUMP 钩子（无断言改动）
crates/aether-app/tests/fixtures/spec_baseline_volumes.json  # 82 件 ×（Windows 原值 + Linux 实测值）
docs/evidence/waves/WP-I4/REPORT.md                       # 本文件
docs/evidence/waves/WP-I4/ubuntu_run.log                  # 合并总日志（环境/门禁/OCCT/scripts/台账/平台 fixture/两平台对照/UNVERIFIED）
docs/evidence/waves/WP-I4/ci_yml.diff                     # ci.yml 完整 diff
docs/evidence/waves/WP-I4/proven_red.json                # 结构化红证据（R1 首跑 / R2 旧格式强制 canonical + WARN）
docs/evidence/waves/WP-I4/REVIEW.md                      # 独立审查报告（有条件可信；D-021 前置修复后 0 阻塞）
docs/evidence/baseline_changes/ledger.jsonl              # 追加 1 条 WP-I4 基线变更记录（D-021 记账）
docs/evidence/waves/WP-I4/raw/                            # 各命令原始日志 + 平台实测 JSON + 旧 fixture 回退日志
```
