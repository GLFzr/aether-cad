# tools/docs_gate — 文档自述数字门禁（WP-S13）

**一句话**：文档里的实测数字**不再手写**——从仓库内已提交的实测台账/JSON 渲染进 `<!-- AUTO:… -->` 块，`check.py` 校验"文档 == 实测"，不一致即 FAIL。

对应工作包：`docs/NEXT_ROUND_PLAN_V3.md` §4.2 **WP-S13**（D02/D03）；
判据：`docs_consistency_gate`（脚本比对文档数字与实测 JSON），并且在 **CI**（`.github/workflows/ci.yml`）与 **Lead 门禁**（`tools/lead_gate/gates.sh` 的 `DOCS_GATE`）里强制执行。

## 用法

```bash
python tools/docs_gate/check.py          # PASS/FAIL + 差异明细；exit 0 = PASS（CRLF 工作树也 PASS）
python tools/docs_gate/gen.py            # 从实测重写 AUTO 块（幂等；不手改数字）
python tools/docs_gate/selftest.py       # 11 项对照：CRLF/改数字/删块/坏标记/块外手写/勘误短语…
python tools/docs_gate/check.py --show   # 打印每个块的实测渲染结果
python tools/docs_gate/check.py --json out.json   # 事实 + 证据 sha256 + 检查明细
bash tools/docs_gate/acceptance.sh       # 一条命令重放 README/证据日志里的全部自检
bash tools/docs_gate/crlf_fresh_check.sh # B1 证据：fresh worktree / 强制 CRLF / git checkout 三态均 PASS
```

`check.py` 强制 stdout/stderr 为 UTF-8 + LF（Windows 控制台默认 GBK/CRLF 会写坏证据日志）。

## 数据源（单一数据源，禁止在代码里自带测试数）

| 事实 | 来源 | 维护者 |
|---|---|---|
| **测试数量（唯一来源）** | `docs/evidence/docs_gate/test_counts.json`（`default` / `occt` / `source` / `updated_at`） | **Lead 每波门禁后覆盖** |
| Gate-S 修复前基线 v1 fast | `docs/evidence/gate_s/report_baseline.json` | WP0.2 冻结（v1） |
| Gate-S 修复前基线 v1 full | `docs/evidence/gate_s/report_full.json` | 同上 |
| Gate-S 当前 v2 基线 fast | `docs/evidence/gate_s/report_baseline_v2.json` | gate-s/baseline-v2 冻结（见 `docs/evidence/gate_s/FREEZE.md`） |
| Gate-S 当前 v2 基线 full | `docs/evidence/gate_s/report_full_v2.json` | 同上 |

- `evidence.py` **不含任何测试数字**；缺文件/缺字段/`counts` 合计 ≠ `cases_total` 等都按致命错误处理（fail-closed）。
- 文档里 v1 与 v2 分两组渲染、分别标注「修复前基线 v1」/「当前 v2 基线」，不把 v1 的 lie 数当"当前验收基线"。
- 报告 `repo_dirty=true` 时渲染成「被测源码 `<commit>`（工作树含未提交改动）」，不把 dirty 运行伪装成干净 commit。
- 每个来源的 sha256 都记录在 `--json` 输出里，便于复核。

## 数字块标记

```markdown
<!-- AUTO:test-counts -->
（gen.py 从实测渲染出的内容）
<!-- /AUTO:test-counts -->
```

- 标记（HTML 注释）对渲染无影响，文档正常阅读/构建。
- 两种排版：**block**（标记各占一行，多行内容）与 **inline**（标记在同一行，例如 README 的 bullet 内）。
- 未注册的块名、重复块、只有一半的标记 → 一律 FAIL。

已注册块：`test-counts`、`test-counts-inline`、`gate-s-v1-baseline`、`gate-s-v1-full`、`gate-s-v2-baseline`、`gate-s-v2-full`。
每个文件的必需块见 `blocks.py` 的 `REQUIRED_BLOCKS`：
- `README.md` → `test-counts-inline`
- `docs/CAPABILITY_SCOPE.md` §1.1 → `test-counts` + v1 两组 + v2 两组

## 行尾（CRLF）处理

仓库 `core.autocrlf=true` 且没有 `.gitattributes` 时，fresh checkout/merge 会把文档写成 CRLF，曾经让门禁**必红且无法自愈**（审查 B1）。现在两层防护：

1. **代码层**：所有文档按字节读取后先 `CRLF → LF` 归一化再比对（`blocks.normalize_newlines` / `read_doc`），不依赖工作区行尾；
2. **仓库层**：根 `.gitattributes` 写 `*.md text eol=lf`（以及 `tools/docs_gate/* text eol=lf`），fresh checkout 直接是 LF。

`selftest.py` 有"CRLF 文档必须 PASS / CRLF+改坏数字必须 FAIL"两项正/负控制。

## 除数字块以外，check.py 还检查

1. **§12b 7 条勘误的机器判据**（`errata_checks.json`）：每条勘误至少一个「文件 + 关键短语」断言（如 `Contract v3.1` + `stride-7`），弥补 Gate-S 冻结语料里 `C-AUDIT-D02-errata` 只查 `"D17"` 的弱点（审查 M1）。
2. **块外手写数字扫描**（`outside_numbers.json`）：会漂移的数字（当前块的 case/pass/lie/S、`test_counts.json` 两值，以及 `extra_numbers` 里的历史值 241/188/260/194/59）在 AUTO 块之外出现即 **FAIL**（README/CAPABILITY_SCOPE），可配置白名单（审查 M2）。
3. **Gate-S 文档类 `repo_check` 镜像**：静态求值 `tools/gate_s/cases/*.json` 中目标是 `README.md` / `docs/**.md` 的断言（只读，不改冻结语料）。
4. **禁用旧自述**：`BANNED_LITERALS`——已被实测推翻或无法核实的手写数字（`75 / 82`、`175 Rust`、`58 frontend`、`51 Python` 等）不得重新出现。

## 负向对照（证明门禁不是摆设）

```bash
python tools/docs_gate/selftest.py
```
3 项正控制（同步文档 PASS、CRLF PASS、CRLF 下改数字 FAIL 的前提）+ 8 项负控制：改坏一个数字、CRLF+改数字、删必需块、标记不配对、未注册块 ID、重复块 ID、旧的 `75 / 82` 回写、块外手写漂移数字、删除勘误关键短语。任一未被捕获即 selftest FAIL。

## 维护约定

1. 实测变了（新合并、新门禁跑完）：Lead 先更新 `test_counts.json`（必要时重跑 Gate-S 出 v2/v3 报告），再 `python tools/docs_gate/gen.py`，再 `check.py`。
2. **不要手改 AUTO 块里的数字**，也不要为了"让门禁过"改证据文件（WP-S13 红线）。
3. 新增数字块：在 `blocks.py` 注册 `BlockSpec`、必要时加进 `REQUIRED_BLOCKS`，在文档里放标记，然后 `gen.py`。
4. 新增 §12b 勘误：在 `errata_checks.json` 加一条（文件+关键短语），`check.py` 自动纳入。
5. 允许出现在文档里的非漂移数字（日期、章节号、WP 编号等）不需要配置；`outside_numbers.json` 只拦**会漂移**的那组数。
