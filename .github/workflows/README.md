# CI 状态：**UNVERIFIED**（不是"绿"，也不是"红"）

本目录只有一份 [`ci.yml`](./ci.yml)。它**从未在 GitHub 上执行过**：v0.1.0 时仓库还没有 `git remote`，GitHub Actions 无从触发。因此：

- **不要**在 README、release notes、issue 回复里写"CI 通过"。
- **不要**加 CI 徽章去指 `actions/workflows/ci.yml/badge.svg`——那个 URL 在没有远端仓库时 404，在有远端但从未跑过时同样没有意义。
- 目前所有"门禁绿"都来自**本地/WSL 复现**，原始日志在 `docs/evidence/waves/`。

## 1. 四个 job 与它们的本地复现状态

`ci.yml` 的四个 job 全部钉在 `ubuntu-24.04`（不是 `ubuntu-latest`，避免 runner 镜像滚动悄悄改变结论）。

| job | 覆盖什么 | 本地复现状态（WSL2 Ubuntu 24.04，rustc/cargo 1.99.0） |
|---|---|---|
| `rust-check` | `cargo fmt --check`、`clippy -D warnings`、cadrum 钉版、默认构建是纯解析的断言、workspace 测试、docs_gate 测试数台账、CLI 冒烟（help/eval/export/拒绝退出码）、测试名台账无回退 | **已复现**：默认套件 262 passed / 0 failed（分支基点 `5a64300`） |
| `occt-check` | 下载并校验 OCCT 8.0.1 rev4 预编译包 → 设置 `OCCT_ROOT` → kernel+occt crate 与 app 的 OCCT 套件、OCCT 测试名台账 | **已复现**：kernel+occt 135 passed、app 62 passed（同基点） |
| `scripts-check` | 全部辅助脚本 `py_compile`、`docs_consistency_gate`、脚本单测 | **已复现**：PASS + 51 unit tests |
| `frontend-check` | `pnpm install --frozen-lockfile`、`tsc --noEmit`、`vitest`、生产构建、bundle 不含 mock payload 的断言 | **未复现**：WSL 镜像里没有 node/pnpm；本机 Windows 上有 `vitest` 与 `vite build` 的本地记录，但**不等价**于该 job |

原始输出：`docs/evidence/waves/WP-I4/ubuntu_run.log`（及同目录 `raw/`）。跨平台唯一被观测到的差异（`porsche911/02_Front_Bumper_Apron`，|dV|/V ≈ 9.87e-7）按平台各自记录、用同一 1e-7 容差比对，**没有**用放宽容差吸收。

## 2. 本地怎么复现

```bash
# 三构建门禁（fmt + docs gate + clippy + 产品默认/解析/OCCT 三套测试 + 测试名台账）
bash tools/lead_gate/gates.sh <wave>

# 交付侧门禁（audit --strict + fmt + clippy + workspace tests）
bash tools/fsec_gate.sh --full

# 诚实性仪器（Gate-S 全量语料，跑在真实产品/解析二进制上）
python tools/gate_s/run.py --full --builds analytic,default --json docs/evidence/gate_s/report_final.json
```

OCCT 相关的 job 需要 `OCCT_ROOT` 指向 `occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`（Windows）或 CI 下载的 Linux 版；不设它时 OCCT 桥会静默缺失，只在日志里 warning。

## 3. 首次推送之后要做什么（给接手的人）

1. 推上去，看第一条 run 的真实结果——**跑过之后**才允许把 README 的 `CI` 徽章从 `unverified` 改成 `passing`/`failing`。
2. 把第一个 run 的结论写回本文件（放一行 "首个 hosted run: <日期> <结论> <run 链接>"），不要只改徽章。
3. 如果 `frontend-check` 首次就红，先查是不是 `apps/workbench-ui/prebuilt.integrity.sha256` 与 `dist` 不同步，而不是先改断言。
4. `ci.yml` 的改动属于发布/流水线责任面（当前由 Lead 负责），改之前先有一条本地或 hosted 的实跑证据。

## 4. 已知不稳定项（写在这里，免得下次当成新 bug）

- OCCT 并发 flake：测试统一 `RUST_TEST_THREADS=1`，并已用 `OcctProcessGuard` 串行化；放宽线程数是**倒退**。
- STEP 字节不逐次可复现：`FILE_NAME` 时间戳写真实导出时刻（这是审计 P2 清零的代价）。要钉字节请设 `AETHER_STEP_TIMESTAMP`；回归基线只锁结构与计数。
