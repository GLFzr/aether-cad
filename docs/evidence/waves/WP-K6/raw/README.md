# WP-K6 原始日志（raw evidence）

> 目的：补 REVIEW（rev-bf1）建议 **K6-B2** —— REPORT §2 的套件数字（87 / 84）、§4.4 的 fmt/clippy 结论、§3 的 proven-red 都要有原始日志可复核。
> 本目录只放**只读日志**；不改任何产品代码/测试/门禁脚本。

## 采集口径与环境

- 采集时间：**2026-12-06 02:42–02:54（Asia/Shanghai）**，即 WP-K6 实现完成、定版提交前后。
- 采集位置：`G:\newcad\.worktrees\WP-K6`（分支 `task/WP-K6`）；产品/测试内容对应实现提交 **`1e6258c`**（合并提交 `3330e66`）。
- 环境：Windows；`PATH` 含 `/c/Users/zsfzr/.cargo/bin`；`TMP=TEMP=G:\newcad\target\tmp`；`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K6`；OCCT 相关命令另设 `OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；`cargo` 一律 `-j 1`（clippy 为 `-j 2`）。
- **重要口径**：这些是 **WP-K6 定版时的冻结数字**。当前 master 已合入后续 WP，重跑同类命令会得到不同计数；本目录不主张当前 master 的数字。

## 文件清单

| 文件 | 命令（工作目录 `.worktrees/WP-K6`） | exit | 支撑 REPORT 的哪条声明 |
|---|---|---|---|
| `tests_lang_kernel_default_87p0f.log` | `cargo test -j 1 -p aether-lang -p aether-kernel` | 0 | §2 判据 5：21 个测试二进制、**87 passed / 0 failed**（`grep -c "test result: ok" = 21`） |
| `tests_kernel_occt_84p0f.log` | `cargo test -j 1 -p aether-kernel-occt --features occt` | 0 | §2 判据 6：13 个测试二进制、**84 passed / 0 failed**（`grep -c "test result: ok" = 13`） |
| `criteria_lang_7p0f.log` | `cargo test -j 1 -p aether-lang --test wp_k6_transforms -- --nocapture` | 0 | §2 判据 1/2/3 + 非法输入：**7 passed / 0 failed**；含三条判据的实测值（`translate:` / `rotate:` / `scale:` 行） |
| `criteria_occt_3p0f.log` | `cargo test -j 1 -p aether-kernel-occt --features occt --test wp_k6_transforms -- --nocapture` | 0 | §2 判据 7（OCCT 后端）：**3 passed / 0 failed**；含 OCCT 侧实测值 |
| `criteria_auto_kernel_1p0f.log` | `cargo test -j 1 -p aether-kernel --features occt --test wp_k6_transforms_auto -- --nocapture` | 0 | §2 判据 7（AutoKernel 路由）：**1 passed / 0 failed**；含两后端归属与体积 |
| `contract_v3_2_3p0f.log` | `cargo test -j 1 -p aether-contracts --test contract_v3_2` | 0 | §1 动作 5 / §4.2：契约 v3.2 可执行形式 **3 passed / 0 failed** |
| `clippy_workspace_all_targets_0w.log` | `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | 0 | §4.4 / 建议 B5：全 workspace 全 target **0 warning**（`Finished` 结尾，无 `error`/`warning`） |
| `proven_red_lang_0p7f.log` | `cargo test -j 1 -p aether-lang --test wp_k6_transforms`（产品代码临时回退到 fork-point `8fffb25`，测试文件为定版内容 sha256 `05ac3cca…`） | **101** | §3：`test result: FAILED. 0 passed; 7 failed`；7 条 failure message 即 evaluator 的 `Unsupported AetherScript pipeline operation '<op>'` |
| `fmt_all_check_fix_branch.log` | `cargo fmt --all -- --check`（**补采**：2026-12-07 于修复分支，master `8609d58`） | 0 | §4.4：格式检查通过。**口径**：WP-K6 定版时的 fmt 检查当时只记录了 exit=0、未保留输出；本条是补采的当前树复跑，内容经 W6c/W6d 门禁 `FMT=0` 交叉覆盖 |

## 复核方法

```bash
# 套件计数（与 REPORT §2 判据 5/6 对得上）
grep -c "test result: ok" docs/evidence/waves/WP-K6/raw/tests_lang_kernel_default_87p0f.log   # 21
grep -c "test result: ok" docs/evidence/waves/WP-K6/raw/tests_kernel_occt_84p0f.log          # 13
grep -E "test result:" docs/evidence/waves/WP-K6/raw/tests_lang_kernel_default_87p0f.log \
  | awk -F'[ ;]' '{p+=$4; f+=$6} END {print p, f}'                                             # 87 0
grep -E "test result:" docs/evidence/waves/WP-K6/raw/tests_kernel_occt_84p0f.log \
  | awk -F'[ ;]' '{p+=$4; f+=$6} END {print p, f}'                                             # 84 0
# proven-red（红：退出码与失败数）
grep -E "test result|FAILED" docs/evidence/waves/WP-K6/raw/proven_red_lang_0p7f.log
```

## 为什么不能在本分支重跑出同样数字

- WP-K6 的判据测试跑在**当时**的 `.worktrees/WP-K6` 与私有 `CARGO_TARGET_DIR` 上；当前 master 已推进（W6d 后包含 K2/K4/K5/K7/K8 等），同一命令的测试数量/二进制数已变化（见 `docs/evidence/waves/W6d/gates.summary` 的 `TESTNAME_NEW_*`）。
- OCCT 侧需要 `OCCT_ROOT` 预编译包与 vendored cadrum；本目录仅证明**定版时**的实测，不替代 Lead 门禁的当前树数字。
