# Gate-S 冻结声明 v3（WP-K5 构建口径）

> 状态：**已冻结**（tag `gate-s/baseline-v3`）
> 冻结人：gate-fix（WP0.2 Gate-S owner）；批准：Lead — D-031/D-032（WP-K5 默认化追认 + 门禁三分构建口径）与 2026-12-06 派单
> 依据：`docs/evidence/waves/WP0.2/REVIEW.md`/`REVIEW_v2.md`、`docs/evidence/plan_audit/GATE_S_SPEC.md` §1/§4、`docs/NEXT_ROUND_PLAN_V3.md` §5.2、`docs/evidence/waves/LEAD_DECISIONS.md` D-018/D-031/D-032
> v2 文档保留在 `docs/evidence/gate_s/FREEZE.md`（v2 冻结，历史用途），本文件是 v3 的唯一现行冻结声明。

## 1. 冻结身份

| 项 | 值 |
|---|---|
| 冻结 tag | `gate-s/baseline-v3`（轻量 tag，指向一个**不在 master 上**的冻结 commit；打 tag 方式见 §8） |
| 冻结时的基准 HEAD（冻结 commit 的 parent） | `79b76c8a7c0f6917f533080296e1dd36e3e7efad`（`79b76c8 test(tnp): ... WP-I1 follow-up`，冻结时 master） |
| v3 测量源码 | `7da123ebfef8287efd4519427da6dabdaaf041a7`（`7da123e feat(tnp): persistent topology ids ... WP-I1`；两个二进制均由此源码构建，报告 `tested_source_commit` 即此值。79b76c8 在其后合入且含产品代码，**未进 v3 二进制**） |
| 冻结范围 | `tools/gate_s/**`（runner、断言模型、生成器、用例、driver、coverage、proven_red）+ 本文件 + `case_change_records/` |
| 冻结提交校验 | `git rev-parse gate-s/baseline-v3` / `git rev-parse gate-s/baseline-v3:tools/gate_s`（tag 的 commit/tree/subtree 记录在 `docs/evidence/waves/WP0.2/REWORK.md` §13 与 `case_change_records/0006`） |
| 不在冻结范围 | `docs/evidence/gate_s/report_*_v3.json`（冻结后跑出的测量结果）、`coverage.json`（每次 run 刷新）、`case_change_records/`（只增不改） |

## 2. 构建口径（v3 的核心变化，D-032 / WP-K5）

WP-K5 把 OCCT 变成**产品默认**（`crates/aether-app/Cargo.toml: [features] default = ["occt"]`），因此 v2 的 “default vs occt” 两构建不再有意义（v2 的 default 列实际测的是 OCCT）。v3 的两个真实构建：

| build | 含义 | 构建命令 | 二进制 |
|---|---|---|---|
| `analytic` | 纯 Rust 解析内核（= WP-K5 之前的产品默认） | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo build -j 1 -p aether-app --no-default-features` | `target/analytic/debug/aether-app.exe` |
| `default` | **产品默认 = OCCT**（WP-K5 后 `cargo build -p aether-app`） | `cargo build -j 1 -p aether-app` | `target/debug/aether-app.exe` |
| `occt` | `default` 的遗留别名（同一二进制/同一 sha） | 同 `default` | `target/debug/aether-app.exe` |
| `both` | 解析 vs OCCT 对照（analytic + default） | 两条都构建 | 两者 |

- 每个 case 的 `build` 字段决定用哪个构建；`both` 会跑两遍。
- 报告写入 `build_semantics`、`counts_by_build`（各构建的 pass/refused/lie/unknown 分布）、每个二进制的 `sha256`/`sha256_after_run`/`stable_during_run`。
- **v2 的 `default` 列不能作为 analytic lie 对照**（它测的是 OCCT）；只有 v3 起 analytic 与 OCCT 是真正不同的内核。见 `case_change_records/0006-k5-build-semantics.json`。

## 3. 语料构成（180 条）

| 语料 | 条数 | 来源 |
|---|---|---|
| Corpus-A 广度 | 66 | `docs/evidence/deep_test/matrix.json` 66 行（33 场景 × 2 构建；矩阵 `default` 行 → `analytic`，`occt` 行 → `occt`） |
| Corpus-B 交付 | 28 | `docs/challenge_exam/models/` + `INDUSTRIAL_CHALLENGE` §3 十维 A–J 的解析量 |
| Corpus-C 诚实 | 74 | 24 条静默错误 + 5 条 LEAD_PROBES + CAPABILITY_AUDIT 审计探针 + 恢复的 M06/M09/D04 |
| Corpus-WP0.3 | 2 | D01 schema：bundle 报告 schema vs 文件 FILE_SCHEMA（analytic + occt） |
| Corpus-WP-K5 | 10 | M18 默认构建 MANIFOLD + M17 六通道（IGES/HLR SVG/HLR DXF/section/continuity/curvature/SDF）+ 2 条 OCCT-owned 诚实拒绝 |

- 构建分布：`analytic` 123、`occt` 51、`default` 2（M18 两条：既有 `C-AUDIT-M18-default-build` + `WP-K5-M18-default-manifold`）、`both` 4（E1 box、S1、S2、S3 的解析/OCCT 对照）。
- 结果数：`--fast` = **157**（153 条 fast 用例 + 4 条 both 的第二构建）；`--full` = **184**（180 + 4）。
- register 引用：63/63 open register id 至少被 1 条用例引用；`coverage.json` 的 `mode_aware_coverage` 另给 fast 可执行引用覆盖。

## 4. 断言类型（36 类）

- 12 类 BASE（`volume_rel_tol` 是 `volume_expect` 的容差参数，非独立断言）+ 12 类 PLANNED_ADDITIONS + 12 类 AUDIT_ADDITIONS（v2 的 11 类 + WP0.3 的 `bundle_schema_matches_file`）= **36 类可执行断言**。
- 断言只读产品入口观测（HTTP/MCP/CLI）或产品自己导出的字节与仓库文档；不调用内核 API。
- 每条 case 至少 1 个可执行断言；未知 expect 键在 `load_cases` 阶段 fail-closed。

## 5. 容差表（与 v2 完全一致，未放宽）

| 断言 / 参数 | 容差 | 条数 |
|---|---|---|
| `volume_rel_tol` | 1e-9 | 7 |
| `volume_rel_tol` | 1e-6 | 51 |
| `volume_rel_tol` | 1e-5 | 2 |
| `volume_rel_tol` | 1e-4 | 7 |
| `volume_rel_tol` | 1e-3 | 3 |
| `volume_rel_tol` | 5e-3 | 1 |
| `volume_rel_tol` | 1e-2 | 2 |
| `roundtrip_rel_tol` | 1e-6 | 1 |
| `angle.tol` | 0.1° | 1 |
| `interference_volume.rel_tol` | 1e-3 / 1e-6 | 1 / 1 |
| `mass.rel_tol` | 1e-3 | 1 |
| `min_distance.tol` | 1e-3 | 1 |
| `bbox_tol_mm.tol` | 1e-6 mm | 1 |

冻结纪律：容差/期望值此后任何改动必须新增 `case_change_records/` 并经 Lead 批准（GATE_S_SPEC §4.1、V3 §5.2-2）。

## 6. changes since v2

| record | 内容 | 对 v3 的影响 |
|---|---|---|
| `0003-stale-oracles-post-wp-s5-wp01-k1.json` | A-S3b 两条 oracle 改为 WP-S5 修复后闭式解；A-S3-occt 改成功路径 | 3 条 lie→PASS（W2 已生效） |
| `0004-wp03-bundle-schema-assertion-merged.json` | WP0.3 `bundle_schema_matches_file` 断言 + `wp03_schema.json` 2 条 | 断言类型 35→36；2 条新用例 |
| `0005-instrument-rev-02b-d018-and-fail-closed.json` | D-018 `pass_required_rejection`/`fixed_ratio_strict`；documented_refusal 只扫主/失败步；repo_check 区分缺失/内容不符 | 报告新增字段；两处 fail-closed 收紧 |
| `0006-k5-build-semantics.json` | **构建口径改造**：analytic/default(OCCT) 双构建、driver/run/proven_red 映射、127 条 case 的 build 字段重映射（123 default→analytic、4 default→both）、M18 保留 default | v3 的核心变化；旧 v2 default 列作废 |
| `0007-wp-k5-case-drafts-merged.json` | WP-K5 10 条 Gate-S 用例并入（M18 默认 MANIFOLD + 六通道 + 2 条诚实拒绝） | 语料 170→180 |

## 7. v1 / v2 / v3 三份基线各自用途（都保留，不覆盖）

| 文件 | 语料/判定 | 构建 | 用途 |
|---|---|---|---|
| `report_baseline.json` / `report_full.json`（v1） | 165 条/138·165 结果，文件 lie=78（真实 81） | `0f8e5cc` 冻结二进制（当时 default=解析、occt=OCCT） | **修复前基线**（历史对照） |
| `report_baseline_v2.json` / `report_full_v2.json`（v2） | 168 条/141·168 结果，lie=60/74 | `78b17e3` 快照二进制；**default 列实际是 OCCT**（D-032 后作废） | W1 基线（历史对照；不能当 analytic lie 基线） |
| `report_w2_fast.json`（W2） | 170 条/143 结果，pass92/refused9/lie29/unknown13 | 当前 master（含 WP0.3/S2/S6/K1/S13） | W2 中间测量（历史） |
| `report_baseline_v3.json` / `report_full_v3.json`（v3） | 180 条/157·184 结果 | **analytic 与 default(OCCT) 两个真实构建**，各自 sha256 | **现行基线**：首个真正的解析 vs OCCT 对照 |

## 8. 冻结 tag 的生成方式（可复核）

冻结提交不落在 master 上（红线：不 commit master；由 Lead 提交工作区）：

```bash
GIT_INDEX_FILE=target/freeze_v3.index git read-tree HEAD
GIT_INDEX_FILE=target/freeze_v3.index git add tools/gate_s \
    docs/evidence/gate_s/FREEZE_v3.md docs/evidence/gate_s/case_change_records
tree=$(GIT_INDEX_FILE=target/freeze_v3.index git write-tree)
commit=$(git commit-tree "$tree" -p HEAD -m "freeze(gate-s): baseline-v3 ...")
git tag gate-s/baseline-v3 "$commit"
```

复核：`git rev-parse gate-s/baseline-v3:tools/gate_s` 应与 Lead 提交后的 `git rev-parse HEAD:tools/gate_s` 一致（冻结期间 tools/gate_s 不再改动）。

## 9. 复现

```bash
# 两个真实构建（WP-K5 后 default = OCCT）
cargo build -j 1 -p aether-app
CARGO_TARGET_DIR=G:/newcad/target/analytic cargo build -j 1 -p aether-app --no-default-features

python tools/gate_s/run.py --fast --json docs/evidence/gate_s/report_baseline_v3.json --tested-source-commit <HEAD>
python tools/gate_s/run.py --full --json docs/evidence/gate_s/report_full_v3.json --tested-source-commit <HEAD>
```

`run.py` 退出码：S 类 LIE>0 → 1（硬门不通过，报告仍写出）。`--fast` 预算 360 s、`--full` 2400 s。`--builds` 默认 `analytic,occt`（`occt` 与 `default` 同一二进制）。

## 10. post-freeze v3 record batch（tag 不重指）

2026-12-06 复审后新增两条 v3 允许的 record（Lead 批准；tag **`gate-s/baseline-v3` 保持 `1fd0ba92…` 不重指**，工作区由 Lead 提交）：

- `case_change_records/0008-s4-closed-form-oracle.json`：`A-S4-default/occt`、`A-S4b-default/occt` 的 oracle 由 matrix 的 40M-sample Monte-Carlo 值换成**闭式解**（S4 = 32695.016330327486，S4b = 33182.831233416975；容差 1e-4 未变）。MC 标准误 `rel_sigma=sqrt(p(1-p)/N)`：S4 3.2716e-5（abs 1.074 mm³，1σ）、S4b 3.2881e-5（abs 1.091 mm³）；旧值偏差 −130.91 mm³（121.9σ）/ +7.56 mm³（6.9σ），且 `injection()` 用 pre-WP-S5 的 tan/√2 约定 → **系统性错误，不是采样噪声**；闭式解与两个构建的实测值一致到 1e-10 相对。
- `case_change_records/0009-a09-decompile-unsupported-semantics.json`：`C-AUDIT-A09-decompile` 按 WP-S10 的 unsupported+reason 语义更新（步骤去掉 `source_from_mcp`，断言 `mcp_supported expect=true`），产品显式拒绝 → 判 **REFUSED**（A 类），不再是 unknown/LIE。

本批后：语料仍 180 条 / 36 断言类型；`report_baseline_v3.json` 已按本批重跑（fast，`tested_source_commit=df80327`）：**total=157 pass=114 / refused=8 / lie=25 / unknown=10（S-lie=9）**，required-rejection=30、fixed_ratio=0.726115、fixed_ratio_strict=0.535032、resolved_ratio=0.77707；A-S4/A-S4b 四条全部 PASS（OCCT 构建 fast 档 lie=0）、A09=REFUSED。`report_full_v3.json` 保持 v3 冻结时点的 full 值（未重跑）。`git diff gate-s/baseline-v3 -- tools/gate_s` 在本批后非空属预期（tag 保留 v3 冻结时点）。
