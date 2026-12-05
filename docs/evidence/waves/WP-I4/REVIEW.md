# WP-I4 独立审查报告（REVIEW）

- 审查对象：`task/WP-I4`，worktree `G:/newcad/.worktrees/WP-I4`，HEAD `a99f11f`，base `5a64300`；审查时 master 为 `8fffb25`（`git diff master...HEAD` 的 merge-base 即 `5a64300`，master 在 base 之后**未再改**本分支触及的 3 个文件，`git diff 5a64300..master -- <3 files>` 为空）。
- 审查方式：无项目历史记忆的独立复核；只读分支代码/证据，另做独立复跑与破坏性验证。**未改仓库任何代码/fixture/CI、未提交。**
- 写入声明：本文件是本次审查唯一写入仓库的文件（worktree 内 untracked；`git status` 其余干净）。
- 环境：WSL2 `Ubuntu-24.04`（Ubuntu 24.04.4 LTS，kernel 6.6.87.2-microsoft-standard-WSL2，4 vCPU / 7 GiB，rustc/cargo 1.99.0，`OCCT_ROOT=/root/occt-cache` 231 MB / `include/opencascade` 7134 项）；Windows 侧 rustc/cargo 1.99.0（MSVC）。分支源码经 `rsync -a --exclude target --exclude .git --exclude .worktrees` 复制到 WSL `/root/rev-i4`，副本 3 个关键文件 SHA256 与分支一致：fixture `1ceb1297…a81e1c`、测试 `e6a59428…1d099a1e`、`ci.yml` `bdb0998c…5b19ede0`。

## ① 判定

**有条件可信。**

- **技术层：通过。** 报告声称的判据经本审查独立复跑全部成立；未发现作弊（容差未改、无删测试/`#[ignore]`、无 `|| true`/`continue-on-error` 假绿、无静默降级、未越界改产品代码）。
- **审计层：3 条合并前置（均为流程/文档，不是代码缺陷）：**
  1. **Lead 裁决无留痕**：`docs/evidence/waves/LEAD_DECISIONS.md`（84 行，D-001…D-017）**没有 WP-I4 条目**，但 `REPORT.md:7,22,80,148,149,169` 多处自称"Lead 裁决 D（平台感知 fixture）"；且 V3 给本 WP 的 scope 是 `.github/workflows/**`（`docs/NEXT_ROUND_PLAN_V3.md:157`），实际改了 `crates/aether-app/tests/**`（写范围扩张）+ 测试比较逻辑（`baseline_changes/README.md:6` 明确"不改测试逻辑"）。按该文件头注"每个扩大 write scope / 改动既有期望值的裁决都在此留痕"，必须补一条裁决记录（建议 D-018）。
  2. **基线变更未入台账**：`docs/evidence/baseline_changes/ledger.jsonl` 共 15 行、**0 条 WP-I4**。按 `README.md:3-19`（"本仓库唯一合法出口"、"必须…追加一行"），新增 82 条平台期望值（其中 1 件 9.87e-7 实质变化）应入账；建议内容见 ④ P1-2。
  3. **`proven_red.json` 缺失**：V3 §3 四件套第 3 件要求 `docs/evidence/waves/<WP>/proven_red.json`（`docs/NEXT_ROUND_PLAN_V3.md:75`）；本分支证据目录只有 `REPORT.md / ci_yml.diff / ubuntu_run.log / raw/`，未见该文件也未在 REPORT §3 声明 D-008 式豁免（D-008 只豁免纯文档/契约包）。红的**实质证据存在**（`raw/test.log`：修复前 Linux 262 中 261 passed/1 failed，9.870e-7 > 1e-7），但未按其他 WP 的结构化格式落盘。
- **硬阻塞（代码/数据层）：0 个；合并前置：3 条。**
- **对任务书破坏性判据①的重要更正**：方案 D 生效后把容差 1e-7 收到 **1e-9 仍然绿**（Linux 记录对 Linux 实测逐位复现，9.87e-7 只在跨平台比较时出现）；"9.87e-7 差异真实、1e-7 仍紧"应通过"强制 Linux 使用 Windows canonical 记录"或"fixture 的 linux 值改成 Windows 值"来证明——两者均红在 9.870e-7（见 ③）。这是任务书预期与实现语义的差异，**不是分支缺陷**，但 Lead 不应按"1e-9 必须红"的字面判据判本案不通过。

## ② 判据复跑表

| # | 判据/声称 | 本审查实际命令/方法 | 实测 | 结论 |
|---|---|---|---|---|
| 1 | fixture **只增不改**：82 件原 Windows `volume_mm3` 逐字节不变 | `git show master:` vs `HEAD:` fixture；Python 解析 + 正则抽取 82 个 `"volume_mm3": <number>` 原始 token 逐一比较 | part 集合 82=82，无增无删；82/82 原始数字文本**完全相同**（且均等于对应 f64 的 `repr`）；除新增 `volume_mm3_linux` 外每件其余字段（`is_watertight`）不变；`unique_parts/faceted_parts/all_watertight` 不变 | **通过**（但有 2 个顶层字段被删，见 ④ P2） |
| 2 | 82 件各有 `volume_mm3_linux` 新增记录 | 同上解析 | 82/82 件都有；`platforms{}` 块新增在 fixture:2-5 | **通过** |
| 3 | `volume_mm3_linux` **真的在 Linux 上采集**，不是抄 Windows 值 | 在 WSL 用 `AETHER_SPEC_BASELINE_DUMP` 独立重采 3 次（首次运行、强制重建后 S0、破坏性验证还原后 S5），逐值比对 fixture 与 3 份 dump | 3 份 dump 平台字段均为 `linux`；3 份 dump **逐位相同**；3 份均与 fixture 的 `volume_mm3_linux` **82/82 逐位相等**；与 Windows canonical 的 max `|dV|/V=9.870069720e-07`（`porsche911/02_Front_Bumper_Apron.stp`），其余 81 件 max `2.624e-09` | **通过**（真实 Linux 实测且可复现） |
| 4 | 按平台择值；**容差常量未改（1e-7）** | 读 `spec_parameterization_eval.rs` diff；`git diff master...HEAD` 统计 | `SPEC_DRIFT_REL_TOL: f64 = 1e-7` 在 test.rs:52，**1 行未动**；`git diff` = **+127/−1**，唯一删除行是旧 `baseline["volume_mm3"]` 取数行，被平台择值块（test.rs:279-296，`volume_record_key()` test.rs:80-94）替换；无 per-part 例外、无 `#[ignore]` | **通过** |
| 5 | 旧格式 fixture（无平台记录）回退是 **WARN** 而非静默通过 | WSL 删除 82 条 `volume_mm3_linux` 后跑 T12.2（S4） | 先打印 1 条 `WARNING: no platform-specific baseline record (volume_mm3_linux) … falling back to … volume_mm3 … same 1.0e-7 tolerance`，随后 `panicked`，`FAILED. 0 passed; 1 failed`（9.87e-7） | **通过** |
| 6 | WSL `cargo fmt --all -- --check` | 强制重建（touch 108 个 `.rs`）后执行 | `FMT_EXIT=0`，输出为空 | **通过** |
| 7 | WSL `cargo clippy --workspace --all-targets -- -D warnings` | 同上，强制重新 check | `CLIPPY_EXIT=0`；日志含 10 个 `Checking aether-*`（10/10 crate 全查） | **通过** |
| 8 | WSL `cargo test --workspace --no-fail-fast -j 2` = 262/262 | 强制重建后从 `/root/rev-i4` 重新编译（10 个 workspace crate `Compiling … (/root/rev-i4/…)`，1 m 03 s）并运行 | `TEST_EXIT=0`；51 个 test target 合计 **262 passed / 0 failed / 0 ignored** | **通过** |
| 9 | Windows 同测试 1/1 | `cargo test -p aether-app --test spec_parameterization_eval default_specs_reproduce… -- --nocapture`（worktree 自建 target，真实编译 3 m 23 s） | `1 passed; 0 failed`，**51.56 s**，exit 0（另：直接执行测试 exe 亦 `1 passed`，47.30 s） | **通过**（环境注记见 ⑤） |
| 10 | Linux OCCT 资产 + occt 套件 step1 | WSL `cargo test -j 1 -p aether-kernel -p aether-kernel-occt --features occt` | `KERNEL_EXIT=0`；22 个 target **135 passed / 0 failed** | **通过** |
| 11 | Linux occt 套件 step2 | WSL `cargo test -j 1 -p aether-app --features occt` | `APP_EXIT=0`；14 个 target **62 passed / 0 failed** | **通过** |
| 12 | ci.yml YAML 语法 / 命令与实测一致 | PyYAML 6.0.4 `safe_load`；22 个 `run:` 块逐个 `bash -n`（LF 归一化后） | YAML OK：4 jobs `[rust-check, occt-check, frontend-check, scripts-check]`，触发 `push/pull_request`；22/22 `bash -n` 通过；0 tab；4 个 job 全部 `runs-on: ubuntu-24.04`（ci.yml:37,150,249,282）；fmt/clippy/test 三条命令与 master 逐字相同（diff 未触及） | **通过** |
| 13 | ci.yml 新增的两个**冻结测试名台账**步在 Linux 可执行且不假绿 | 把 ci.yml:124-142、229-245 的命令**原样**在 WSL 执行（`$RUNNER_TEMP` 指向临时目录） | `OK: 262 default-suite tests, 0 of the 241 frozen names missing`；`OK: 197 OCCT tests, 0 of the 188 frozen names missing` | **通过** |
| 14 | ci.yml **无假绿**（`|| true`、`continue-on-error`、`if: false`、改命令） | 全文扫描 + 与 master 对比 | 0 处 `continue-on-error` / `if: false` / 注入 `exit 0`；仅有 2 行 `|| true`（ci.yml:65,69，`grep -c` 计数 0 的惯用法）与 master 同位置同写法（master:44,48），非本分支新增；三条门禁命令与本地实测一致 | **通过** |
| 15 | 未删测试/放宽断言/加 ignore | `git diff master...HEAD` 逐文件看；`#[test]` 计数；`#[ignore]` 扫描 | 仅 3 个非产品文件改动（`ci.yml`、测试、fixture）+ evidence；测试文件 9 个 `#[test]`（master 也 9），0 `#[ignore]`，`+127/−1` 无断言删除 | **通过** |
| 16 | 越界改动 | `git diff --name-status master...HEAD` | 代码/配置侧只有 3 个文件：`.github/workflows/ci.yml`、`crates/aether-app/tests/spec_parameterization_eval.rs`、`crates/aether-app/tests/fixtures/spec_baseline_volumes.json`；无产品代码、无契约、无 Gate-S 基线改动 | **通过**（但 `crates/aether-app/tests/**` 超出 V3 scope 列，见 ④ P1-1） |
| 17 | UNVERIFIED 项如实保留 | 核对 REPORT §5.2、`ubuntu_run.log` §15、ci.yml 顶部注释 | 两处均明写 **GitHub Actions 托管运行 = UNVERIFIED**（本仓库 `git remote` 为空，已核）与 **frontend-check = UNVERIFIED**（WSL 无 node/npm/pnpm，已核 `MISSING: node/npm/pnpm`）；未把 UNVERIFIED 标绿 | **通过** |
| 18 | 报告与 raw 证据自洽 | 交叉核对 `raw/*` 与 REPORT | 首轮 `test.log` = 261 passed/1 failed（与 §2.3 一致）；`occt_kernel_tests.log`=135/0；`occt_app_after_fix.log`=62/0；`test_names_default.now`=262 行、`_occt.now`=197 行；`raw/ledger.txt` 记 241/188 冻结、missing 0、new 21/9；`pre_platform.json` 与 master fixture **sha256 完全相同**（`463bbce4…`）；`ci_yml.diff` 与 `git diff master...HEAD -- ci.yml` **逐字节相同**（124 行）；`occt_setup.log` 的 expected sha256 与 ci.yml `OCCT_ASSET_SHA256` 一致（`93ab1605…e406`）；`raw/ubuntu_env.txt` 与本审查实测 WSL 环境一致 | **通过** |

## ③ 破坏性验证记录

所有改动只在 WSL 的 `/root/rev-i4`（分支 worktree 的临时副本）内做；每个阶段先从 `/root/rev-i4-out/pristine/` 还原再进入下一阶段；最终两个文件 SHA256 与分支一致：测试 `e6a59428…1d099a1e`、fixture `1ceb1297…a81e1c`。仓库 worktree 全程 `git status` 干净。

1. **S0（先确认"真实重建"也能绿）**：`touch` 测试文件强制 cargo 重编译 → `1 passed; 0 failed`，37.27 s，dump 到 `linux_observed_run2.json`（与 run1、run3、fixture 逐位相同）。
2. **S1（任务书①字面判据）容差 1e-7→1e-9，平台记录保留**：`sed` 改 test.rs:52 → **exit 0，`1 passed; 0 failed`，36.60 s（仍绿，未变红）**。原因：平台记录生效后 Linux 是 Linux-vs-Linux 逐位比较，9.87e-7 只在"Linux 实测 vs Windows canonical"时出现；该判据的字面前提已被方案 D 消解。**这不是门失效**——见 S2 / S5 / 下面第 6 条 P。
3. **S2（真正证明 9.87e-7 真实、1e-7 仍紧）强制 Linux 使用 canonical Windows 记录**：把 `volume_record_key()` 的 Linux 分支 `Some("volume_mm3_linux")` 改为 `Some("volume_mm3")`（模拟方案 D 之前的行为），容差恢复 1e-7 → **exit 101（红）**：
   `porsche911/02_Front_Bumper_Apron.stp: volume drifted -9.500983e0 mm^3 (|dV|/V=9.870e-7 > 1.0e-7); baseline 9626054.894667 vs rebuilt 9626045.393683`。
4. **S3（任务书②）fixture 的 linux 值改成 Windows 值**：82 件 `volume_mm3_linux := volume_mm3`，容差 1e-7、平台记录机制不变 → **exit 101（红）**，同一断言、同一数值（9.870e-7）→ 证明平台记录选择**确实在起作用**，不是死数据。
5. **S4 旧格式回退**：删除全部 82 条 `volume_mm3_linux` → 打印 WARNING 一次 + 回退 canonical + **exit 101（红）**，同一 9.870e-7 → 回退有告警、不会静默通过。
6. **P（附加敏感性复核；日志 `spec_s6_perturb_2e-7.log`）**：把 `porsche911/02_Front_Bumper_Apron.stp` 的 linux 记录 ×(1+2.0e-7) → **exit 101（红）**，`|dV|/V=2.000e-7 > 1.0e-7` → 平台记录生效后 1e-7 仍是真实的门。
7. **S5 还原复绿（日志 `spec_s5_final_restored.log`）**：还原 pristine 测试/fixture → `1 passed; 0 failed`，34.73 s；随后强制重建全量套件 262/262（② 第 8 行）。两文件 SHA256 与分支一致。

结论：`9.87e-7` 的跨平台差异**真实存在**；`1e-7` 容差**未放宽**且仍是有效的宽紧门；平台记录**真的在参与比较**；旧格式回退**有 WARN**。破坏性验证全部按预期变红/变绿。

## ④ 问题清单（按严重度，文件:行号）

**P1（合并前置，审计留痕缺失）**
1. **Lead 裁决无书面留痕**：`docs/evidence/waves/LEAD_DECISIONS.md`（全文件 84 行，最后一条 D-017；无 WP-I4）vs `REPORT.md:7,22,80,148,149,169` 的"Lead 裁决 D"表述；`docs/NEXT_ROUND_PLAN_V3.md:157` 的 scope 为 `.github/workflows/**`，但分支改了 `crates/aether-app/tests/spec_parameterization_eval.rs` 与 `crates/aether-app/tests/fixtures/spec_baseline_volumes.json`。建议补一条裁决记录（例如 D-018），至少写明：批准写范围扩张到上述 2 个 tests 文件；批准"平台分档记录、容差不变"的方案 D；明确本点是 `baseline_changes/README.md:6`"不改测试逻辑"的例外授权；Windows canonical 记录保持逐字节不变。
2. **`docs/evidence/baseline_changes/ledger.jsonl` 无 WP-I4 行**（该文件 15 行，0 条 WP-I4；`docs/evidence/baseline_changes/README.md:3-19` 规定"唯一合法出口"、必须追加）。**判断：需要记一行（至少 1 行）**，建议如下（`old` = Linux 此前实际比较的 Windows canonical 值）：
   ```json
   {"wp":"WP-I4","date":"2026-12-06","file":"crates/aether-app/tests/fixtures/spec_baseline_volumes.json","key":"assemblies.porsche911.parts[\"02_Front_Bumper_Apron.stp\"].volume_mm3_linux","old":9626054.894666523,"new":9626045.393683229,"rel_delta":-9.87006972e-7,"why":"同一源码在 Linux(WSL2 Ubuntu 24.04.4, rustc 1.99.0) 上的精确体积与 Windows canonical 记录相差 -9.500983 mm^3（|dV|/V=9.870e-7）；本审查 3 次独立重采逐位复现（作者另有一次 RAYON_NUM_THREADS=1 记录），来源为跨平台 libm/求和顺序差异，不是几何/参数回归；按平台分档记录而不是放宽容差，Windows volume_mm3 逐字节不变","proven_red_commit":"5a64300","evidence":"docs/evidence/waves/WP-I4/raw/test.log（修复前 Linux 红：|dV|/V=9.870e-7 > 1e-7，baseline 9626054.894667 vs rebuilt 9626045.393683）; raw/linux_observed.json; ubuntu_run.log §2.3/§12; REPORT.md §2.3/§2.4"}
   ```
   其余 81 件为亚容差平台噪声（max 2.624e-9）：严格按 README 字面它们也是"新增的期望值"，是否逐件入账（82 行）由 Lead 定；**9.87e-7 这 1 件必须入账**。
3. **`docs/evidence/waves/WP-I4/proven_red.json` 缺失**（`docs/NEXT_ROUND_PLAN_V3.md:75` 四件套第 3 件；本目录只有 REPORT/ci_yml.diff/ubuntu_run.log/raw/）。实质红的证据在 `raw/test.log` 与 `ubuntu_run.log` §5a，建议补一个结构化文件（可仿 `docs/evidence/waves/WP-S3/proven_red.json` 的格式：`baseline_commit: 5a64300`、`test: default_specs_reproduce_the_recorded_baseline_assemblies`、`command: cargo test --workspace --no-fail-fast -j 2`（WSL）、`exit_code: 101`、`output_summary`、`raw_log: raw/test.log`）。若认为本 WP 属 D-008 式豁免，需在 REPORT §3/§5 明写豁免依据。

**P2（低危，诚实性/文档精度）**
4. **fixture 两个顶层元数据字段被删且 REPORT 未提**：master 的 `"captured_from"`、`"note"`（master fixture 尾部）在 HEAD fixture 中不存在（HEAD 顶层只剩 `platforms` + `assemblies`）。虽然 82 个 `volume_mm3` 确实逐字节保留、测试也不读这两个字段，但 `REPORT.md:149`"原 volume_mm3 逐字节保留；新增 platforms 说明"给人的"只增不改"印象不完整；且被删的 `note` 原文含"any part must reproduce to SPEC_DRIFT_REL_TOL with no per-part exemption / T-DETERMINISM"这类口径说明。建议：恢复这两个字段（与 `platforms` 并存），或在 REPORT §2.4/§4.1 明写"captured_from/note 被 platforms 取代"。
5. **未支持平台（macOS 等）回退语义**：`spec_parameterization_eval.rs:80-94` 对非 Windows/Linux 返回 `None`，`test.rs:279-293` 回退到 Windows canonical 记录并 WARN。这是 **fail-closed**（不会假绿；真回归仍超 1e-7），但 macOS 可能因平台浮点差异出现**假红**。建议在 `platforms{}` 或测试注释中明写"macOS 未支持、仅回落并告警"，或按需增加 darwin 记录。

**P3（可忽略/风格）**
6. `platforms{}` 块（fixture:2-5）纯文档、无任何代码校验，拼写/缺项不会被测试发现。
7. WARN 用 `eprintln!`（test.rs:96-108），在 GitHub Actions 里不会变成 `::warning::` 注解（仅日志可见），属可读性小项。

## ⑤ 未验证处（明确不猜）

1. **GitHub Actions 托管运行 = UNVERIFIED**（与报告一致）：本仓库 `git remote` 为空、未推送，托管运行从未发生；本审查只做了 WSL2 本地复现（Ubuntu 24.04.4 WSL ≠ GitHub 托管 `ubuntu-24.04` 镜像的完整包集，`ubuntu-24.04` runner 上真实结果仍未知）。
2. **frontend-check = UNVERIFIED**：WSL 无 node/npm/pnpm（本审查实测 `MISSING: node/npm/pnpm`），未安装、未运行 `pnpm install/typecheck/test/build`。
3. **OCCT Linux 资产的下载/摘要步骤本身未由本审查重跑**：`/root/occt-cache` 是既存缓存（231 MB、7134 头文件），未留 tar 包可复算 sha256；作者 `raw/occt_setup.log` 记录了 `sha256sum -c` OK 且 expected 值与 ci.yml 一致；本审查独立确认了该缓存上的 OCCT 编译/链接/运行（135/0 + 62/0），但"从 URL 重新下载并校验字节"这一步只有作者日志。
4. **macOS/其它平台行为**：只有编译期 `cfg` 静态推断，无法在本机运行 macOS 验证（见 ④ P2-5）。
5. **Windows 全量 262 未重跑**：本审查按任务只重跑了 T12.2 单测试（绿）；作者 REPORT §5.2 也自述未重跑 Windows 全量，Lead 合并前应按门禁跑全量。
6. **Windows 默认 `%TEMP%` 环境注记**：本审查环境用默认 `%TEMP%` 跑 T12.2 时，测试在 `ScratchDir::new` 建临时目录处报 `拒绝访问 (os error 5)` 而**在断言前**失败（该 ScratchDir 代码与 master 相同、本分支未改）；把 `TEMP/TMP` 指到 worktree 内目录后同一测试 1/1 绿（51.56 s）。作者自己的 `raw/windows_after_fix.log` 是默认环境绿（59.72 s）。判断为本次审查会话的沙箱/Temp ACL 环境差异，不是分支缺陷，但记录在此。

## ⑥ 附：本审查实际执行的命令（摘要）

```text
# 同步（WSL 内，只读分支 worktree）
rsync -a --exclude target --exclude .git --exclude .worktrees /mnt/g/newcad/.worktrees/WP-I4/ /root/rev-i4/
# 强制重建后门禁（/root/rev-i4，CARGO_TARGET_DIR=/root/aether-i4/target, OCCT_ROOT=/root/occt-cache）
touch 108 个 crates/**/*.rs；cargo fmt --all -- --check；cargo clippy -j 2 --workspace --all-targets -- -D warnings
cargo test -j 2 --workspace --no-fail-fast
cargo test -j 1 -p aether-kernel -p aether-kernel-occt --features occt
cargo test -j 1 -p aether-app --features occt
python3 -m py_compile scripts/*.py；python3 -m unittest discover -s scripts/tests -v
# 平台记录独立重采（3 次）与比对
AETHER_SPEC_BASELINE_DUMP=/root/rev-i4-out/linux_observed_runN.json cargo test -j 2 -p aether-app --test spec_parameterization_eval default_specs_reproduce_the_recorded_baseline_assemblies -- --nocapture
# ci.yml 两个新台账步原样执行（见 ② 第 13 行）
# Windows 单测试（worktree 自建 target；TEMP/TMP 指向 worktree 内目录）
cargo test -j 2 -p aether-app --test spec_parameterization_eval default_specs_reproduce_the_recorded_baseline_assemblies -- --nocapture
```

证据/日志位置：WSL `/root/rev-i4-out/`（fmt_forced.log、clippy_forced.log、full_test_forced.log、occt_*_review.log、linux_observed_run1/2/3.json、spec_s0…s5.log + spec_s6_perturb_2e-7.log、destructive_summary.txt）；Windows `/tmp/rev-i4/`（windows_spec_run.log、windows_spec_run2.log、windows_direct_exe.log）。以上均不在仓库内。
