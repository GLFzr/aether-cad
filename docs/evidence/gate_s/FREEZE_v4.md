# Gate-S 冻结声明 v4（WP-X1 语料/仪器增补）

> 状态：**已冻结**（冻结对象 = 本分支 `task/WP-X1` 的 `tools/gate_s/**` + 两个
> `case_change_record`；tag 由 Lead 在合并后打，见 §8）
> 冻结人：impl-x1（WP-X1 Gate-S 全量报告）；批准：Lead — D-039/D-045 与 2026-12-07 两次裁决
> 依据：`docs/evidence/plan_audit/GATE_S_SPEC.md` §1/§4、`docs/NEXT_ROUND_PLAN_V3.md` §4.6 WP-X1、
> `docs/evidence/waves/LEAD_DECISIONS.md` D-013/D-018/D-034/D-039/D-045
> 前序冻结：v1 `gate-s/baseline`、v2 `gate-s/baseline-v2`（`FREEZE.md`）、v3 `gate-s/baseline-v3`
> （`FREEZE_v3.md`，构建口径）。**本文件是 v4 的唯一现行冻结声明。**

## 1. 冻结身份

| 项 | 值 |
|---|---|
| 冻结范围 | `tools/gate_s/**`（model/run/coverage/proven_red/driver/selftest + cases + case_change_records） |
| 冻结基线 | 分支 `task/WP-X1`；上游 master 基线 `8609d58`（Lead 的 D-044/D-045 提交） |
| 冻结 commit | 由 Lead 在合并时记录（本文件随合并进入 master）；语料 SHA-256 见 §3 |
| 不在冻结范围 | `docs/evidence/gate_s/report_final.json`（测量结果）、`coverage.json`（每次 run 刷新）、`negative_controls.json`（本阶段台账）、`case_change_records/`（只增不改） |

## 2. v3 → v4 的变化（WP-X1 / D-039）

v3 的缺口（D-039）：产品默认构建（= OCCT，WP-K5/D-032）只有 6 个执行结果、覆盖 **7/63** open
register，因为 123 条产品能力用例被映射到 `analytic` 构建。v4 增补（每一条都向后兼容）：

| # | 变化 | 文件 | 记录 |
|---|---|---|---|
| 1 | case schema 新增可选 `also_builds`（build-family 去重，`occt`==`default`）；`load_cases` fail-closed 校验 | `model.py` | WP-X1 |
| 2 | `select_cases` 用 `case_builds`（无 `also_builds` 时与 v3 输出逐条一致） | `run.py` | WP-X1 |
| 3 | 报告 schema v4：`case_corpus_sha`、`register_coverage`（逐构建执行口径）、`s_lie_count_by_build(_family)`/`s_lie_count_product_default`/`s_lie_count_analytic`、`hard_gate.basis`（D-034：硬门=产品默认构建 S-lie） | `run.py` | WP-X1 |
| 4 | `coverage.py`：`per_build_static_coverage` + `register_coverage_from_results()` | `coverage.py` | WP-X1 |
| 5 | `proven_red.py` `--binary BUILD=PATH`（用 preserved 0f8e5cc 二进制现跑负向对照，不必冷构建） | `proven_red.py` | WP-X1b |
| 6 | `check_degraded` 支持 `{'snapshot':'last','expect':bool}`（向后兼容；旧全文档扫描在多特征流水线读到 snapshot 0 恒判 LIE） | `model.py` | WP-X1b |
| 7 | `selftest_select.py`（schema/展开/选择/语料自测） | `selftest_select.py` | WP-X1 |

## 3. 语料构成（v4 = 181 条）

| 语料 | 条数 | 说明 |
|---|---|---|
| Corpus-A 广度 | 66 | `matrix.json` 66 行（33 场景 × 2 build） |
| Corpus-B 交付 | 28 | `INDUSTRIAL_CHALLENGE` 十维解析量 |
| Corpus-C 诚实 | 74 | 24 静默错误 + LEAD_PROBES + CAPABILITY_AUDIT 探针（含 M06/M09/D04 恢复） |
| Corpus-WP0.3 | 2 | D01 bundle schema（analytic + occt） |
| Corpus-WP-K5 | 10 | M18 默认 MANIFOLD + M17 六通道 + 2 条诚实拒绝 |
| **WP-X1 新增** | **1** | `C-AUDIT-S16-fillet-product-no-truncation`（产品默认：16 凸边全部圆角、无截断、EXACT、无降级） |

- 语料 SHA-256：`4394d11084012b33…`（全值见 `run.py` 报告字段 `case_corpus_sha`；生成规则 =
  排序文件名 + 内容字节）。**注**：本表早前草稿曾记录 D-046 语料修正前的旧值 `3f20c7e9a110832d…`，以最终 `report_final.json`/§10 的 `case_corpus_sha` 为准（WP-X1 REVIEW F1）。
- 构建分布（`case_builds` 展开后）：`analytic` 127、`default` 125、`occt` 51。`--full` 结果数
  **303**（127 + 125 + 51）；`--fast` 结果数见报告。
- `also_builds:["default"]` 新增在 **117 条** analytic 产品能力用例上（4 条 `kind:"repo"` 台账用例
  不加，产品默认覆盖按 **60/63** 报，D02/D03/M23 披露为"无产品构建可观测证据"）。
- register 引用：**63/63** open register 至少被 1 条用例引用（`coverage.json`）；产品默认构建
  执行覆盖 60/63（静态/执行同值；缺 D02/D03/M23）。
- 其他 WP 草案用例（D6/I2/I7/K8/K9/I9）：**未安装**。D6/I9 需要仪器尚未实现的断言类型（D045 要求新用例必须能在产品默认构建执行）；K8 草案因 rev-k8 审查未收口、且会改变 register 分母与负向对照台账，延后到 X2/后续 WP；I2 无新用例（仅既有 M09 用例改动）；I7/K9 无草案文件。详见 `docs/evidence/waves/WP-X1/REPORT.md` §2.3。

## 4. 断言类型（36 类，未增减）

- 12 BASE + 12 PLANNED_ADDITIONS + 12 AUDIT_ADDITIONS = **36 类可执行断言**；`model.ALL_ASSERTION_TYPES`
  与 `ASSERTION_FUNCS` 相等（模块内 assert）。
- `check_degraded` 的 dict 形式是**同一断言类型**的参数扩展，不新增类型。
- 每条 case 至少 1 个可执行断言；未知 expect 键/无断言 case 在 `load_cases` 阶段 fail-closed。

## 5. 容差与断言变化（只收紧/只增，未放宽）

| case | 变化 | 依据 |
|---|---|---|
| `C-AUDIT-S16-fillet-truncate` | 断言 `degraded:true` → `degraded:{snapshot:last,expect:true}`；build 保持 analytic（去掉 also_builds） | WP-X1b；旧断言读 snapshot 0 恒 LIE |
| `C-AUDIT-S16-fillet-product-no-truncation` | **新增**：产品默认正面能力断言（degraded=false + watertight + honest + AP242 + bytes>0） | WP-X1b |
| `C-AUDIT-M22-cli-82` | 新增 manifest 结构断言（`unit_volume_mm3`/`density_source`/`unique_step_files` + 33 parts + 统一 STEP） | WP-X1b；Lead 授权 |
| `C-AUDIT-R04-handle-growth` | `max_growth` 5 → **2**（收紧） | WP-X1b；Lead 授权 |
| `C-AUDIT-D02-errata` | `contains "D17"` → Contract v3.1 四个正文标记 + `errata_checks.json` 存在（加强） | WP-X1b；Lead 授权 |
| `C-AUDIT-M12-surface` | 旧 must_fail（sphere 必须拒绝）→ 正面能力断言（体积 4/3πr³ + honest + AP242）；build `both` | WP-X1；WP-K7 已实现 sphere，旧前提过时 |
| `A-S9-default` / `A-S9-occt` | `volume_expect` 6,984,000 → **9,144,000**（frame 6,984,000 + 未被消费的 col2 2,160,000；D-046 multi-root 聚合） | WP-X1c；D-046；容差 1e-6 不变 |
| `A-S10-default` / `A-S10-occt` | `volume_expect` 64,000 → **128,000**（两个 40³ root 聚合；D-046） | WP-X1c；D-046；容差 1e-6 不变 |

**没有任何容差被放宽**；上述全部是收紧、新增或"修正被 bug 冻结的期望"（D-046 多体聚合，有独立算术依据）。
其余用例的断言/期望值/容差一字未改。

case_change_record 索引：`WP-X1.json`（also_builds 117 + M12）、`WP-X1b-s16-and-strengthenings.json`
（S16 改判+新用例、M22/R04/D02 加强、check_degraded 扩展）、`WP-X1c-d046-multi-root-oracle-fix.json`
（A-S9/A-S10 volume oracle 修正，Lead (D-046)）。

## 6. 构建口径（与 v3 相同，未变）

| build | 含义 | 命令 | 二进制 |
|---|---|---|---|
| `analytic` | 纯解析内核（WP-K5 前的产品默认） | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo build -j 1 -p aether-app --no-default-features` | `target/analytic/debug/aether-app.exe` |
| `default` | **产品默认 = OCCT** | `cargo build -j 1 -p aether-app` | `target/debug/aether-app.exe` |
| `occt` | legacy 别名（与 default 同一二进制） | 同上 | `target/debug/aether-app.exe` |
| `both` | analytic + default | 两条都构建 | 两者 |

最终 full 报告记录两个二进制 **sha256** 与 `stable_during_run`；`tested_source_commit` = 两个二进制
构建时的产品源码 commit（`product_sources_dirty_at_start=false` 时即 run 开始的 HEAD）。

## 7. 负向对照台账（WP-X1 阶段 B）

`docs/evidence/gate_s/negative_controls.json`（v2）：**157 条对照 / 59 个 register**
（146 `frozen_v1_baseline` + 10 `fresh_proven_red` + 1 `historical_repo_replay`）。
条数 ≥ 覆盖条数（63）；4 个 gaps（M08/M17/M25/R04）逐条有理由与证据，其中 M17/M25 按 Lead 裁决
记为"契约/范围决议，无可构造的行为负向对照"。

## 8. 打 tag 方式（与 v3 相同，由 Lead 执行）

冻结提交不落在我方分支之外的 master 上时，Lead 合并后用工作区之外的 index 生成：

```bash
GIT_INDEX_FILE=target/freeze_v4.index git read-tree HEAD
GIT_INDEX_FILE=target/freeze_v4.index git add tools/gate_s docs/evidence/gate_s/FREEZE_v4.md \
    docs/evidence/gate_s/case_change_records
tree=$(GIT_INDEX_FILE=target/freeze_v4.index git write-tree)
commit=$(git commit-tree "$tree" -p HEAD -m "freeze(gate-s): baseline-v4 (WP-X1 also_builds + S16/M22/R04/D02 records)")
git tag gate-s/baseline-v4 "$commit"
```

复核：`git rev-parse gate-s/baseline-v4:tools/gate_s` 应等于 Lead 合并后 `git rev-parse HEAD:tools/gate_s`
（冻结后 `tools/gate_s` 不再改动）。

## 9. 复现

```bash
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target
cargo build -j 1 -p aether-app
CARGO_TARGET_DIR=G:/newcad/target/analytic cargo build -j 1 -p aether-app --no-default-features
python tools/gate_s/selftest_select.py
python tools/gate_s/run.py --full --builds analytic,default \
    --tested-source-commit <HEAD> --json docs/evidence/gate_s/report_final.json
```

`run.py` 退出码：产品默认构建 S 类 LIE > 0 → 1（D-034 硬门；报告仍写出；analytic 残余只披露）。
`--fast` 预算 360 s、`--full` 2400 s。

## 10. 最终 full 的二进制与源码身份（已回填）

**FINAL（2026-12-07，`docs/evidence/gate_s/report_final.json`，sha256 `e011ee1c488c3588251812a96b42c1c57e2858e5012590691d21d416fdc76244`）**：

| 项 | 值 |
|---|---|
| run | `--full --builds analytic,default`，303 results，耗时 395.2 s（预算 2400 s，budget_ok） |
| `tested_source_commit` | `a881a358b0a49fe77a735d69d97879070fe7c6ac`（master 上最后一个改 `crates/`/`apps/` 的 commit） |
| `final_master_head` | `00ee897`（`git diff a881a35..00ee897 -- crates apps` **为空** → 本次 full 对最终 master 有效，未重跑） |
| `repo_head_at_merge_time` / `repo_head_at_run` | `760ab6c`（task/WP-X1 合并冻结 master 的提交） |
| default 二进制 sha256 | `c537a03febd8e012ce819fb1e726ffe4c3b10d7b21975480cd8b5346238c3ace`（stable_during_run=true） |
| analytic 二进制 sha256 | `46c83bf109fce725c4fde0d97d2f05f4892e60bad3e6a63c9c4661fccbc387d9`（stable_during_run=true） |
| 语料 sha / 条数 | `4394d11084012b33818e43a8fa073a5ae499dc0a0b7b958ed8e24aca497105eb` / 181 条（117 also_builds） |
| 产品默认 S 类 LIE（D-034 硬门） | **0 → PASS**（进程 exit 0） |
| 解析构建 S 类残余 | 2（`B-C-fillet-default`、`C-LEAD-1-fillet-default-step`，映射 WP-S2；不声称清零） |
| register 执行覆盖 | 产品默认 60/63、解析 56/63、union 63/63 |
| 负向对照 | 157 条 / 59 register（pre-fix 证据）+ `post_fix_verification`（S 类 lie→pass） |
| 四数 | pass 227 / refused 24 / LIE 34 / unknown 18；fixed 0.749175（strict 0.534653）、resolved 0.828383 |

provenance 另存 `docs/evidence/gate_s/report_final_provenance.json`（含报告 sha256 与"测量源码 = 最终 master 产品源码"的等价性声明）。

**PRELIM 历史（不作结算依据）**：`docs/evidence/waves/WP-X1/raw/report_prelim.json` + `prevalidation/`（私有副本二进制，
S-lie 5，后经 WP-SLIE 修复归零）。
