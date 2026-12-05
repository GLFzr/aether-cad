# 行为基线变更台账（baseline changes ledger）

本目录是本仓库**唯一合法**的「既有测试期望值 / 基线数据变更」出口。任何 WP 需要改动既有测试里钉住的
期望值（fixture 体积、面数、体积基线、门禁计数等），必须：

1. **不改测试逻辑**：不删断言、不放宽容差、不加 `#[ignore]`、不删用例——只换被钉住的数据；
2. **在 `ledger.jsonl` 追加一行 JSON**（一行一条，不写注释、不写数组包装），字段固定如下：

| 字段 | 含义 |
|---|---|
| `wp` | 工作包 id，如 `"WP-S3"` |
| `date` | 变更日期 `YYYY-MM-DD` |
| `file` | 被改的文件（仓库相对路径） |
| `key` | 被改的键/位置（JSON path 或人类可读定位） |
| `old` / `new` | 旧值 / 新值（数字或字符串，全精度） |
| `rel_delta` | 相对变化 `(new-old)/|old|`，科学计数 |
| `why` | 为什么这是修复的必然结果（物理/几何推导，不是"测试挂了所以改"） |
| `proven_red_commit` | 证明修复前行为（旧基线）可复现的 commit sha |
| `evidence` | 证据路径列表（raw 日志、REPORT 章节），须含「旧值精确复现」与「新值来源」 |

3. 在对应 `docs/evidence/waves/<WP>/REPORT.md` §4 写原值/新值/相对偏差/为什么必然/其它件无漂移证据；
4. Lead 合并时逐行复核台账与本 WP 的 REPORT/证据。

追加示例：

```json
{"wp": "WP-XX", "date": "2026-12-06", "file": "path/to/fixture.json", "key": "dotted.path[0].volume_mm3", "old": 1.0, "new": 2.0, "rel_delta": 1.0e0, "why": "…", "proven_red_commit": "0f8e5cc", "evidence": "docs/evidence/waves/WP-XX/raw/…"}
```

第一条正式记录：WP-S3（凸性标签修复导致 2 个布尔后倒角/圆角件的体积变化）。
