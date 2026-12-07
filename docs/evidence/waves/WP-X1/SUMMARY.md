# WP-X1 SUMMARY（FINAL）

> 最终 full：`docs/evidence/gate_s/report_final.json`（sha256 `e011ee1c488c3588251812a96b42c1c57e2858e5012590691d21d416fdc76244`）
> `tested_source_commit` = `a881a358b0a49fe77a735d69d97879070fe7c6ac`；`final_master_head` = `00ee897`
> （`git diff a881a35..00ee897 -- crates apps` 为空 → 本次 full 对最终 master 有效，未重跑）；
> `repo_head_at_merge_time` = `760ab6c`；两 canonical 二进制 `stable_during_run=true`。

| 指标 | 值 |
|---|---|
| 产品默认构建（default 125 + occt 51）pass/refused/LIE/unknown | 138 / 15 / **15** / 8 |
| 解析构建 pass/refused/LIE/unknown | 89 / 9 / 19 / 10 |
| **产品默认 S 类 LIE（D-034 硬门）** | **0 → PASS**（exit 0） |
| 解析 S 类残余（披露，不声称清零） | 2（B-C-fillet-default、C-LEAD-1-fillet-default-step → WP-S2） |
| register 覆盖（产品默认 / 解析 / union） | 60/63 / 56/63 / 63/63 |
| 负向对照条数 | 157 条 / 59 register（pre-fix 证据 + post-fix lie→pass 验证）（要求 ≥ 63） |
| resolved_ratio / fixed_ratio / fixed_strict | 0.828383 / 0.749175 / 0.534653 |
| 四桶（全语料 303 results） | pass 227 / refused 24 / LIE 34 / unknown 18 |
| 两 canonical 二进制 sha256 | default `c537a03f…8c3ace`；analytic `46c83bf1…c387d9` |
| 语料 sha / 条数 | `4394d110…7105eb` / 181 条（117 also_builds，含全部 case_change_record） |
| 报告 | `docs/evidence/waves/WP-X1/REPORT.md`（五段齐全） |
| 冻结声明 | `docs/evidence/gate_s/FREEZE_v4.md` §10（最终身份回填） |
| provenance | `docs/evidence/gate_s/report_final_provenance.json` |

**结论**：产品默认构建 **S 类 LIE = 0**（D-034 硬门 **PASS**）；解析侧 2 条 S 类残余逐条披露并映射负责 WP；
产品默认 register 覆盖 60/63；负向对照 157 条 ≥ 覆盖 63。15 条产品默认非 S LIE 为既有 open register，逐条列于 REPORT §3.6。
