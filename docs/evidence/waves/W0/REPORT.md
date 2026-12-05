# W0 波次报告（基础设施与决策）

> Lead 编写 · 2026-12-06 · 详见 `docs/evidence/waves/LEAD_LEDGER.md`、`LEAD_DECISIONS.md`

## 合并了哪些 WP
| WP | 结果 | 审查 |
|---|---|---|
| WP0.1 契约 v3 | 合并 `cf30668`（D7.7/D10/D17 + 11 测试 + v3.1 附录由 S13 加） | rev-01 有条件可信 → 4 缺陷已修 |
| WP0.2 Gate-S 仪器 | 合并 `bd767e2`→`5a64300`（初版）；**返工** `4dcf2a3`：恢复 3 条被删 LIE 用例（v1 真实 lie=81）、status 断言修复、must_fail 组合、M 类 refused 不计 resolved、tag `gate-s/baseline-v2` | rev-02 抓出 2 阻塞 → gate-fix 返还工；rev-02b 复审：核心可信 |
| WP0.3 AP242 | 合并 `85dd769`：A 路线实测 FILE_SCHEMA；**B 路线真 AP242**（vendor cadrum 一行 ffi 补丁），两构建 AP242 + 往返 1.5e-16/2.9e-16 | rev-03 可信（0 阻塞） |
| WP0.4 范围声明 | 合并 `5c59ec5`：README §2.3 + CAPABILITY_SCOPE 8 条解禁台账 | Lead 自查（文档包；独立 REVIEW 待 X2 批次补） |

## 门禁
- 基线：fmt=0 clippy=0 默认 241/occt 188（冻结台账 `W0/test_names_*.txt`）。
- WP0.2 交付后：fast 138 例，v1 lie=81（**真实值**，文件曾误记 78 因删 3 条用例——已 ERRATA）。

## Gate-S 变化
- v1（修复前）：`pass=49 refused=4 lie=81 unknown=11`（S-lie 48）。
- 本波无产品修复，Gate-S 无产品收益；仪器本身可信度提升（删用例→恢复、断言失效→修复）。

## 下一波解锁
Gate-S 仪器可用 → W1 的"修好"类 WP 可举证。
