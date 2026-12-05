# tools/docs_gate — 文档自述数字门禁（WP-S13）

**一句话**：文档里的实测数字**不再手写**——从仓库内已提交的实测台账/JSON 渲染进 `<!-- AUTO:… -->` 块，`check.py` 校验"文档 == 实测"，不一致即 FAIL。

对应工作包：`docs/NEXT_ROUND_PLAN_V3.md` §4.2 **WP-S13**（D02/D03）；
计划原文判据：`docs_consistency_gate`（脚本比对文档数字与实测 JSON）。

## 用法

```bash
python tools/docs_gate/check.py          # PASS/FAIL + 差异明细；exit 0 = PASS
python tools/docs_gate/gen.py            # 从实测重写 AUTO 块（幂等；不手改数字）
python tools/docs_gate/selftest.py       # 负向对照：改坏数字/删块/坏标记必须被捕获
python tools/docs_gate/check.py --show   # 打印每个块的实测渲染结果
python tools/docs_gate/check.py --json out.json   # 事实 + 证据 sha256 + 检查明细
```

`check.py` 强制把 stdout/stderr 设为 UTF-8（Windows 控制台默认 GBK 会把中文输出写坏，证据日志要求 UTF-8）。

## 数据源（只有这些文件里的实测值可以进文档）

| 事实 | 来源 |
|---|---|
| 测试名台账（冻结基线） | `docs/evidence/waves/W0/test_names_{default,occt}.txt`（行数 = 241 / 188） |
| 测试名台账（W1 门禁） | `docs/evidence/waves/W1/test_names_{default,occt}.now`（行数 = 260 / 194） |
| 台账交叉核对 | `docs/evidence/waves/LEAD_LEDGER.md` 的 W1 门禁行（commit / 260 / 194 / 缺失 0 / 新增 19+6） |
| Gate-S 基线 fast | `docs/evidence/gate_s/report_baseline.json` |
| Gate-S 基线 full | `docs/evidence/gate_s/report_full.json` |
| Gate-S W1 fast | `docs/evidence/waves/W1/gate_s.json` |
| 门禁退出码/名称差 | `docs/evidence/waves/W1/gates.summary`（仅作旁证；与测试名台账冲突时以台账为准并告警） |

每个来源的 sha256 都记录在 `--json` 输出里，便于复核。

## 数字块标记

```markdown
<!-- AUTO:test-counts -->
（gen.py 从实测渲染出的内容）
<!-- /AUTO:test-counts -->
```

- 标记（HTML 注释）对渲染无影响，文档正常阅读/构建。
- 两种排版：**block**（标记各占一行，多行内容）与 **inline**（标记在同一行，例如 README 的 bullet 内）。
- 未注册的块名、重复块、只有一半的标记 → 一律 FAIL（不允许"悄悄失效"）。

已注册块：`test-counts`、`test-counts-inline`、`gate-s-baseline`、`gate-s-w1`、`gate-s-full`。
每个文件的必需块见 `blocks.py` 的 `REQUIRED_BLOCKS`。

当前落点：
- `README.md` → `test-counts-inline`
- `docs/CAPABILITY_SCOPE.md` §1.1 → `test-counts` + `gate-s-baseline` + `gate-s-w1` + `gate-s-full`

## 除数字块以外，check.py 还检查

1. **Gate-S 文档类 `repo_check` 镜像**：扫描 `tools/gate_s/cases/*.json` 里 `kind == "repo"` 且目标是 `README.md` / `docs/**.md` 的断言（当前 2 条：`C-AUDIT-D02-errata`、`C-AUDIT-D03-readme`），静态求值。这样文档门禁与 Lead 的验收仪器用同一套判据，不另立标准。
2. **禁用旧自述**：`blocks.py` 的 `BANNED_LITERALS`——已被实测推翻或无法核实的手写数字（如 `75 / 82`、`175 Rust`、`58 frontend`、`51 Python`）不得重新出现。

## 负向对照（证明门禁不是摆设）

```bash
python tools/docs_gate/selftest.py
```
覆盖 6 项：改坏一个数字、删掉必需块、标记不配对、未注册块 ID、重复块 ID、旧的 `75 / 82` 自述回写——每项都必须被捕获，否则 selftest FAIL。

## 维护约定

1. 实测变了（新合并、新门禁跑完）：先更新证据台账/JSON，再 `python tools/docs_gate/gen.py`，再 `check.py`。
2. **不要手改 AUTO 块里的数字**，也不要为了"让门禁过"改证据文件（WP-S13 红线）。
3. 新增数字块：在 `blocks.py` 注册 `BlockSpec`、必要时加进 `REQUIRED_BLOCKS`，在文档里放标记，然后 `gen.py`。
4. 证据文件本身自相矛盾（例如 `W1/gates.summary` 的旧残留）时，`check.py` 以测试名台账为准并打印 `[WARN]`，不阻断 PASS——但必须由 Lead 重跑门禁刷新。
