# CI 状态：**已被 hosted run 验证**（首个全绿：`b4a8f9c`）

本目录只有一份 [`ci.yml`](./ci.yml)。它在 v0.1.0 推送到 GitHub 后**真跑过**，并已按第一次运行的结果收口：

| 运行 | 结论 |
|---|---|
| [48986524811](https://github.com/GLFzr/aether-cad/actions/runs/48986524811) @ `25dbb38` | **五个 job 全绿**（当前 HEAD） |
| 48985127670 @ `523d293` | 红：windows job 的渲染时间冒烟（<250 ms）在共享 runner 上偶发超时。**不是重跑变绿**——改为 `AETHER_RENDER_BUDGET_MS` 由 job 声明预算（CI 2000 ms，本地默认 250 ms），见 §4 |
| [48981545191](https://github.com/GLFzr/aether-cad/actions/runs/48981545191) @ `b4a8f9c` | **五个 job 全绿**（首次通过） |
| 48980182662 @ `bafda6f` | 红：4 个 job。根因见 §2，修正后转绿 |
| 48977320011 @ `50b696c` | 红：首次运行，暴露 5 个真实问题（Node 版本、平台门、fmt） |

## 1. 五个 job 与它们**实际**证明什么

全部钉在 `ubuntu-24.04` / `windows-latest`，不用 `*-latest` 漂移。

| job | 平台 | 证明什么 | 不证明什么 |
|---|---|---|---|
| `rust-check` | ubuntu | 解析构建（`--no-default-features`）的 `fmt` / `clippy -D warnings` / workspace 测试 / 测试数台账与 AUTO 块一致 / CLI 冒烟（help·eval·export·拒绝退出码） / frozen 测试名台账无回退 | **不证明**产品（OCCT）行为 |
| `occt-check` | ubuntu | 下载并校验 OCCT 8.0.1 rev4 预编译包 → 全部 crate 能用 `--features occt` **构建并链接** → `aether-kernel-occt` 的库测试 | **不证明**齿轮/螺纹/螺旋线：NURBS 桥用 MSVC 编译，Linux 上 `has_nurbs_ffi` 恒不成立 |
| `frontend-check` | ubuntu | `pnpm install --frozen-lockfile` → `tsc` → `vitest`（551）→ `vite build` → bundle 无 `MOCK_` | 不证明 UI 的视觉/交互（那在 W9 的桌面审计里） |
| `scripts-check` | ubuntu | `py_compile`、`docs_gate/check.py`、脚本单测、`scripts/` 不得调用 CATIA `Quit()` | 不证明模型正确性 |
| `windows-check` | windows | 同上解析构建的 `fmt` / `clippy` / workspace 测试 / docs gate / **Windows exe 的 CLI 冒烟** | **不证明**产品默认（OCCT）行为 |

**产品默认（Windows + OCCT）的完整门禁没有进 CI**，因为仓库不发布 Windows 版 OCCT 预编译包。它仍是本地门禁：

```bash
bash tools/fsec_gate.sh --full      # audit --strict + fmt + clippy + workspace tests(926) + docs_gate
```

输出归档在 `docs/evidence/`（`gate_full_*.log`）。

## 2. 第一次 hosted run 暴露的真实问题（都修了，不是重跑变绿）

1. **frontend**：pnpm 11 要 Node ≥ 22.13，job 里是 Node 20 → `ERR_UNKNOWN_BUILTIN_MODULE (node:sqlite)`。→ `node-version: 22`。
2. **rust-check**：这个 job 的合同写的是"默认构建保持纯解析"，却在跑产品套件。→ clippy/test 改 `--no-default-features`。
3. **occt-check**：跑了 Linux 上不可能过的行为套件。→ 改为"全 workspace 用 OCCT 构建 + `aether-kernel-occt` 库测试"，并在 job 里写明为什么。
4. **平台门**：`wp_i8_gear.rs` 需要 MSVC NURBS 桥 → `#![cfg(all(feature = "occt", windows))]`；`fsec_battery_eval.rs` 与 `wp_w10_cli_delivery.rs` 断言的是产品构建的实测基线/导入权威 → `#![cfg(feature = "occt")]`；`wp_w10_cli_selection` 的 rollback 无操作用例改为**先测基线再比较**，两个后端都可跑。
5. **fmt**：加平台门后忘记 `cargo fmt`，CI 在 fmt 步骤直接红。→ 已格式化。

**不要**为了变绿删这些平台门或放宽断言：它们标记的是"这个能力在当前工具链下不存在"，不是"测试太严"。

## 3. 本地怎么复现

```bash
# 交付侧门禁（产品默认，Windows + OCCT_ROOT）
bash tools/fsec_gate.sh --full

# CI 的解析范围（与 rust-check / windows-check 等价）
cargo test --workspace --no-default-features

# 文档数字
python tools/docs_gate/gen.py && python tools/docs_gate/check.py

# 诚实性仪器（Gate-S 全量语料）
python tools/gate_s/run.py --full --builds analytic,default --json docs/evidence/gate_s/report_final.json
```

## 4. 已知不稳定项（写在这里，免得下次当成新 bug）

- **OCCT 并发 flake**：测试统一 `RUST_TEST_THREADS=1`，并已用 `OcctProcessGuard` 串行化；放宽线程数是**倒退**。
- **STEP 字节不逐次可复现**：`FILE_NAME` 时间戳写真实导出时刻（审计 P2 清零的代价）。要钉字节请设 `AETHER_STEP_TIMESTAMP`；回归基线只锁结构与计数。
- **测试数台账是平台相关的**：`test_counts.json` 记录 `platform`；不同平台的 job 只做提示、不做等值断言（解析构建与产品构建的数量本来就不同）。
- **渲染时间冒烟是"机器速度"类断言**：`aether-render::headless_vlm` 的 4-quad PNG 用例默认预算 250 ms（本地产品口径），CI 用 `AETHER_RENDER_BUDGET_MS=2000`。它曾在一个共享 runner 上偶发超时；把预算降到"能过"或反复重跑都是错的，声明硬件能力才是。
