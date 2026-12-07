# WP-X1 最终 full 回填清单（FINAL CHECKLIST）

> 用途：收到 Lead “可冻结”通知后按序执行；每完成一项打勾。最终 `report_final.json` 是唯一数据源。
> 状态：**DONE（2026-12-07 21:50）**。最终 full 见 `docs/evidence/gate_s/report_final.json`；PRELIM 证据在 `raw/report_prelim.json`（历史）。

## 0. 冻结协议（Lead 2026-12-07 裁决）

- [x] 确认工作树干净：`git -C G:/newcad status --porcelain` 为空
- [x] 记录 `git rev-parse HEAD` → `repo_head_at_run`
- [x] `git merge master` 到 `task/WP-X1`（master 含 WP-SLIE S-lie 修复、K9、I2、I8 等 Lead 冻结的合并）
- [x] 记录 `git log -1 --format=%H -- crates apps` → `--tested-source-commit`（Lead 会在冻结通知里给确切 sha）
- [x] 确认无其它代理构建（Lead 保证安静窗口）
- [x] `cargo build -j 1 -p aether-app`（`CARGO_TARGET_DIR=G:/newcad/target`）
- [x] `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo build -j 1 -p aether-app --no-default-features`
- [x] 记录两 canonical 二进制 sha256 + 大小（`target/x1_final_binary_sha.txt`）
- [x] `python tools/gate_s/selftest_select.py` = ALL OK
- [x] `python tools/gate_s/run.py --full --builds analytic,default --tested-source-commit <product_commit> --json docs/evidence/gate_s/report_final.json > docs/evidence/waves/WP-X1/raw/report_final.log 2>&1`
- [x] 记录 run exit code（预期 0：产品默认 S-lie=0）
- [x] 立即报告 Lead（含 tip、sha、四数、S-lie 两构建、coverage、负向对照数）；随后 Lead 跑 W7 门禁（不并发）

## 1. 回填位置清单（PRELIM 中所有“待最终 full”的数字/文本）

| # | 文件/位置 | 回填内容 |
|---|---|---|
| 1 | `docs/evidence/gate_s/report_final.json` | 由 run.py 直接写出（schema v4：counts、counts_by_build、ratios、register_coverage、binaries、case_corpus_sha、tested_source_commit、lie_details…） |
| 2 | `docs/evidence/waves/WP-X1/REPORT.md` §0 | 两构建四数 / S-lie（产品默认预期 0、解析残余重新计数）/ register 覆盖 / ratios / 负向对照条数 / 硬门结论 |
| 3 | REPORT §1 | 缺口描述（7/63→最终覆盖数）保持不变；若覆盖数变化（新增/改判用例）更新 |
| 4 | REPORT §2.1/2.2/2.3 | 仪器清单不变；triage 计数（117 also_builds、181 条用例、case_change_record 索引 WP-X1/X1b/X1c） |
| 5 | REPORT §3.1 | 报告路径（report_final.json）、elapsed、repo_head_at_run、tested_source_commit+basis、dirty 标志、canonical 构建命令 |
| 6 | REPORT §3.2 | per-build 四数表（analytic / default / occt）与 S 类 LIE 列 |
| 7 | REPORT §3.3 | 两 canonical 二进制 sha256 + `stable_during_run` + 语料 sha |
| 8 | REPORT §3.4 | 逐构建 register 执行覆盖 + union + 缺的 register（预期仍 D02/D03/M23） |
| 9 | REPORT §3.5 | 负向对照台账数（应仍 157/59；若 S 类修复改变用例 verdict 不改台账）；4 gaps 不变 |
| 10 | REPORT §3.6 | 产品默认 LIE 明细（S 类预期为空；非 S 预期 ~20 条，重新按 JSON 生成） |
| 11 | REPORT §3.7 | 解析残余 LIE 明细（重新生成；S16 已不在内） |
| 12 | REPORT §4.1 | fixed / resolved 两个比值（最终 JSON） |
| 13 | REPORT §4.2 | 产品默认 S 类 LIE：预期“**0 条** → 硬门 PASS”；若不为 0 则逐条保留并 FAIL |
| 14 | REPORT §4.3 | 解析残余 S 类条数与映射（若 S-lie 修复也影响解析构建则重新计数） |
| 15 | REPORT §4.4 | build-semantics 跨构建差异（重新计算 deltas；S16 说明保留） |
| 16 | REPORT §4.5 | 未覆盖 register（D02/D03/M23）、M 类 UNKNOWN 数、M17/M25 决议、gaps |
| 17 | REPORT §5 结论 | 硬门结论（预期 PASS，产品默认 S-lie=0）+ 覆盖/台账/ratios + “最终 full”声明（去掉 PRELIM 横幅） |
| 18 | `docs/evidence/waves/WP-X1/SUMMARY.md` | 全部数字按最终 JSON 重生成 |
| 19 | `docs/evidence/gate_s/FREEZE_v4.md` §10 | 最终 tested_source_commit、两 canonical sha256、corpus sha、报告路径；删除 PRELIM 段或标注“PRELIM 历史” |
| 20 | `docs/evidence/gate_s/coverage.json` | run.py 自动刷新（open 63/63 referenced；per_build 最终） |
| 21 | REPORT §4.6 | 安静窗口说明：canonical 路径、无并发构建、二进制 stable；PRELIM 私有副本的历史说明可保留一句 |
| 22 | `docs/evidence/gate_s/case_change_records/` | 若最终 full 暴露出新的“被 bug 冻结的期望”，按 D-045 追加 record（当前无预期） |
| 23 | 负向对照台账 | 不因最终 full 改（对照是 pre-fix 证据）；仅当新增 gap 时更新 |
| 24 | 建议 Lead tag | `gate-s/baseline-v4`（FREEZE_v4 §8 的 tag 方式），tag 指向合并后 master 的冻结子树 |

## 2. 重新生成报告的命令

```bash
# 从最终 JSON 重生成 REPORT.md / SUMMARY.md（然后再按上表人工校订 §3.1/§4.6 等叙述）
PYTHONIOENCODING=utf-8 python docs/evidence/waves/WP-X1/gen_report.py \
    docs/evidence/gate_s/report_final.json FINAL
```

## 3. 最终验收口径（WP-X1 判据）

- [x] `report_final.json` 存在且 `tested_source_commit` = Lead 给的 product commit
- [x] 产品默认构建 **S 类 LIE = 0**（D-034 硬门，`hard_gate.passed=true`，run exit 0）
- [x] `resolved_ratio` 写入 `report_final.json` 与 REPORT/SUMMARY
- [x] 负向对照条目数（157）≥ 覆盖条数（63）
- [x] 产品默认 register 覆盖 = 60/63（D02/D03/M23 披露）
- [x] 解析构建 S 类残余逐条披露并映射负责 WP（D-034，不声称清零）
- [x] FREEZE_v4 §10 回填、冻结语料 sha 与 report 一致
- [x] 全部改动 commit 到 `task/WP-X1`，tip 报告给 Lead

## 4. 已知风险

- 安静窗口内若有其它 cargo 构建，canonical 二进制可能被替换 → run.py 会做 run 前后 sha 复核（`stable_during_run`）；若 false，本次作废重跑。
- I8/K9 的合并若改变产品行为，可能产生新的 LIE/UNKNOWN → 按实际结果如实写入 REPORT（不隐藏）。
- `--full` 预算 2400 s；PRELIM 实测 427 s（安静时更快），加载态下曾达 ~800 s，仍在预算内。
