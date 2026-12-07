# WP-X1 预验证（PRIVATE BINARY, NOT THE FINAL RUN）

> 生成：impl-x1 · 2026-12-07 21:0x · **这不是最终 full**。最终 full 必须在 Lead 冻结的 master 上
> 用 canonical 二进制重跑（`docs/evidence/gate_s/report_final.json`）。本目录证明：WP-SLIE 的产品修复
> 在**当前 v4 正式语料**（181 条、含全部 case_change_record）上把产品默认 S 类 LIE 归零。

## 1. 被测二进制

| 项 | 值 |
|---|---|
| 路径 | `target/WP-SLIE/debug/aether-app.exe` |
| sha256 | `f10060ddd06b0656d4ff0181e3fe0c25da87c8b4a71cee8a500a847edf424f73` |
| 来源 | impl-slie 分支 `task/WP-SLIE` tip `2226e88`（`fix(product): honest refusals for S15/S02 + multi-body aggregate for S11`）的私有 target 构建 |
| 构建时间 | 2026-12-07 20:54 |

## 2. 语料

- `tools/gate_s/cases/**`：**181 条**，`case_corpus_sha=34c477fcf4fbe255e7b43a6a807c961d83a416299a9142145a30d437d015bb5c`
- 含 `also_builds` 117 条、S16 改判（含新增产品用例）、M12 修正、M22/R04/D02 加强。

## 3. 命令与结果

### 3.1 5 条产品默认 S-lie 定向预验证（+2 条对照）

```bash
python tools/gate_s/run.py --fast --builds default \
  --ids C-SILENT-huge_dim,C-SILENT-tiny_dim,C-SILENT-comments_only,
        C-SILENT-unused_solid_dropped,C-AUDIT-S11-two-let,
        C-AUDIT-S16-fillet-truncate,C-AUDIT-M12-surface \
  --binary-default target/WP-SLIE/debug/aether-app.exe --no-coverage \
  --json docs/evidence/waves/WP-X1/prevalidation/slie_sclass_prevalidation.json
```

结果：`total=6 pass=6 refused=0 LIE=0 unknown=0`（S16 解析侧用例不在 default 选择内，故 6 条），
**产品默认 S-class LIE = 0**，进程 exit 0（D-034 硬门 PASS）。

### 3.2 default-family fast 全量预验证（149 results）

```bash
python tools/gate_s/run.py --fast --builds default \
  --binary-default target/WP-SLIE/debug/aether-app.exe --no-coverage \
  --json docs/evidence/waves/WP-X1/prevalidation/slie_fast_default_full.json
```

| 指标 | 值 |
|---|---|
| results | 149（default 104 + occt 标签 45） |
| counts | pass 117 / refused 13 / LIE 12 / unknown 7 |
| **产品默认 S-class LIE** | **0** |
| hard_gate.passed | True |
| resolved_ratio | 0.872483 |
| fixed_ratio / strict | 0.785235 / 0.563758 |
| register 执行覆盖（default family） | 59/63 |
| 进程 exit | 0 |

剩余 LIE（12）全部是既有**非 S 类**产品缺陷（S02/S11/S15/S16 之外的 open register），不属于 D-034 硬门；
逐条映射见 `../REPORT.md` §3.6。

## 4. 诚实边界

- 本预验证用 **私有 target 的二进制**（`target/WP-SLIE/debug`），不是 canonical `target/debug/aether-app.exe`；
  最终 full 会用 canonical 路径重建并记录 sha256、`stable_during_run`、`tested_source_commit`。
- 预验证是 `--fast`（149 results）；`--full` 的 27 条 slow 用例（CLI/48 孔/housing/asm）未覆盖，最终 full 必须跑完整 303 results。
- 预验证不修改任何证据/台账；仅作为冻结前的信号。
