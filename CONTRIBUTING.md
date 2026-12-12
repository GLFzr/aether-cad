# 贡献指南（CONTRIBUTING）

这个仓库的合并标准只有一条：**结论必须能被机器判定**。"我这边跑通了"不是证据；"测试绿了但断言写的是 `>=`"更不是。

## 1. 环境

- Rust **1.99.0**（`rust-toolchain.toml` 已钉住，含 `rustfmt` + `clippy`）。
- OCCT **8.0.1 rev4** 预编译包，用 `OCCT_ROOT` 指过去。**不设它也能编译与跑解析内核**，但 OCCT 桥会静默缺失（只在日志里 warning）——所以"我这里 NURBS 没反应"通常是这个原因。
- 平台：Windows（产品默认交付面）与 WSL2 Ubuntu 24.04（构建/测试验证面）。目前**没有** Linux 交付件。
- 测试统一 `RUST_TEST_THREADS=1`：OCCT 并发会 flake，放宽线程数是倒退。

## 2. 三种构建语义（不要混用结论）

| 构建 | 命令 | 语义 |
|---|---|---|
| 产品默认 | `cargo test -j 1 --workspace` | `aether-app` 默认 features 含 `occt`，即对外交付的那一套 |
| 纯解析 | `CARGO_TARGET_DIR=target/analytic cargo test -j 1 --workspace --no-default-features` | 无 OCCT 的库路径 |
| OCCT crate 套件 | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt` | OCCT 后端专项 |

三者的门禁脚本：`bash tools/lead_gate/gates.sh <wave>`；交付侧：`bash tools/fsec_gate.sh --full`。

## 3. 提交前必须跑

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
RUST_TEST_THREADS=1 cargo test --workspace
python tools/docs_gate/check.py          # 文档数字门禁，必须 PASS
```

改了 CLI 命令面 → 还要跑 `cargo test -p aether-app --test wp_w10_cli_docs`（文档 ↔ `help --json` 逐字对账）。
改了导出/交付 → 还要跑 `audit_spec_cad.py --strict`（见下）。

## 4. 断言纪律（最容易踩的一条）

- **禁止宽松下界**：不要把精确相等断言改成"≥ 某个下界"（例如把"恰好 63 个标准件"写成"≥ 50 个"），也不要为了"稳"把 `1e-9` 放宽到 `1e-3`。要么精确，要么显式写清为什么只能给区间。
- **新测试必须先证伪（proven-red）**：把被测行为回退/注入错误后测试必须变红，否则它测的不是你以为的东西。证据里记一条 `proven_red` 记录。
- **失败路径要显式**：空交、零间隙、退化几何、不支持的通道 → 返回带原因的拒绝（含内核原句），**不要**返回空结果或 0 体积冒充成功。
- **表示诚实**：真 B-Rep 写 `MANIFOLD_SOLID_BREP`；建不成真 B-Rep 时写 `FACETED_BREP` + warning。这一条不接受"看起来一样"。

## 5. 文档数字纪律

- 会漂移的数字（测试数、Gate-S 用例/pass/lie 数）只能出现在 `<!-- AUTO:... -->` … `<!-- /AUTO:... -->` 块内，由 `python tools/docs_gate/gen.py` 生成、`check.py` 校验。
- **块外手写同类数字会被判 FAIL**（`tools/docs_gate/outside_numbers.json`）。要写具体数字，就写进 `docs/RELEASE_NOTES_*.md` 或 `docs/evidence/**` 里并给出路径。
- 能力声明只能改 `docs/CAPABILITY_SCOPE.md` §1 —— 它是唯一权威来源，README 只是它的子集。

## 6. 证据怎么归档

一个工作包（WP）交付时，在 `docs/evidence/waves/<WP>/` 下给：

1. `REPORT.md`：目标与范围 / 实现要点 / 证据（命令 + 输出 + 路径）/ 诚实边界（`fixed` / `resolved` / `not_covered` 三栏分开）/ 结论。
2. `REVIEW.md`：独立审查（另一个人或另一个无记忆代理）的判定，允许"有条件可信"，但条件必须已满足。
3. 原始日志：`gates.summary`、测试输出、审计输出。日志不要贴进 Markdown 正文，给路径。

`not_covered` 的东西一律写"**当前没有**"，不要写"计划中"当承诺；有解禁条件的，同时写条件（可判定的测试名/阈值）和负责工作包编号。

## 7. 不要提交的东西

`target/`、`exports/`、`apps/workbench-ui/node_modules/`、`apps/workbench-ui/dist/`（均已在 `.gitignore`）。交付物只提交**清单与哈希**，二进制留在本地或走发布流程。`docs/evidence/` 是有意入库的，但单文件别超过几十 MB。

## 8. 提交与 PR

- 提交信息：`type(scope): 摘要`（`feat`/`fix`/`docs`/`test`/`chore`…），正文写"判据 + 证据路径"。
- PR 用 [`.github/PULL_REQUEST_TEMPLATE.md`](./.github/PULL_REQUEST_TEMPLATE.md)：判据测试名、复跑命令、期望输出、证据路径四项必填。
- 语言：文档中文为主，代码标识符/命令/日志/内核错误原句保持英文原文，不要翻译（翻译过的错误信息会让下游 grep 不到）。
- 目前维护模式是"单人 ＋ 代理协作"，所以 PR 也走同一套判据，不因为人少就放松。

## 9. 英文一段

Contributions are accepted on one condition: **the conclusion must be machine-checkable**. Include the assertion test name, a copy-pasteable command, the exact expected output, and an evidence path. Never widen an assertion to make it pass, never present "not implemented" as "planned", and never call a local reproduction a CI pass — hosted CI has not run yet. Capability wording may only be extended through `docs/CAPABILITY_SCOPE.md` §1, and drifting numbers must live inside the generated `AUTO` blocks.
