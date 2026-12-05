# Gate-S 冻结声明 v2

> 状态：**已冻结**（tag `gate-s/baseline-v2`）
> 冻结人：gate-fix（WP0.2 返工）；批准：Lead（D-013，2026-12-06）
> 依据：`docs/evidence/waves/WP0.2/REVIEW.md`（rev-02）、`docs/evidence/plan_audit/GATE_S_SPEC.md` §1/§4、`docs/NEXT_ROUND_PLAN_V3.md` §5.2

## 1. 冻结身份

| 项 | 值 |
|---|---|
| 冻结 tag | `gate-s/baseline-v2`（轻量 tag，指向一个**不在 master 上**的冻结 commit；见 §7 打 tag 方式） |
| 冻结 commit / parent / tree | `65bda45d20d7bea5f05e16a1808904813c3a1b24` / parent `615782c` / tree `49c68fc`（`git rev-parse gate-s/baseline-v2^{tree}`；rev-02b 更正：此前写的“基准 HEAD 78b17e3”实为**测量源码**，不是 tag 的 parent） |
| v2 测量源码 | `78b17e3`（`fix(kernel): bridge handle release + request budget ... WP-K3`；即 v2 语料/断言首次实测所用源码，报告里 `tested_source_commit` 即此值；二者不同属正常：tag 把冻结件挂到冻结时的 HEAD，二进制测的是更早的 W1 基线源码） |
| 冻结范围 | `tools/gate_s/**`（runner、断言模型、生成器、用例、coverage） |
| 冻结提交校验 | `git rev-parse gate-s/baseline-v2` / `git rev-parse gate-s/baseline-v2:tools/gate_s`（subtree sha 记录于 `docs/evidence/waves/WP0.2/REWORK.md`） |
| 不在冻结范围 | `docs/evidence/gate_s/report_*_v2.json`（冻结后跑出的测量结果）、`coverage.json`（每次 run 刷新）、`case_change_records/`（只增不改） |

## 2. 语料构成（168 条）

| 语料 | 条数 | 来源 |
|---|---|---|
| Corpus-A 广度 | 66 | `docs/evidence/deep_test/matrix.json` 66 行（33 场景 × 2 build），体积 oracle = `expected_master`（闭式/蒙特卡洛/slab 积分） |
| Corpus-B 交付 | 28 | `docs/challenge_exam/models/` + `INDUSTRIAL_CHALLENGE` §3 十维 A–J 的解析量（housing 解析链、Steiner 公式、干涉体积 π(98.5²−98²)·4 等） |
| Corpus-C 诚实 | 74 | 24 条 DEEP_TEST §17 静默错误 + 5 条 LEAD_PROBES + CAPABILITY_AUDIT §3 审计探针 + 3 条恢复的 fast 探针（M06/M09/D04） |

- 执行结果数：`--fast` = **141**（141 条 fast 用例 × 各自 build）；`--full` = **168**（全语料）。
- 两种 build：default 127 条、occt 41 条（含 occt 专属用例），`--full` 全部执行。
- register 引用：63/63 open register id 至少被 1 条用例引用；`coverage.json` 的 `mode_aware_coverage` 另行给出 fast 档可执行引用覆盖。

## 3. 断言类型（35 类）

- 12 类 BASE（`volume_rel_tol` 是 `volume_expect` 的容差参数，非独立断言 → 12 类可执行）+ 12 类 PLANNED_ADDITIONS + 11 类 AUDIT_ADDITIONS = **35 类可执行断言**，`model.ALL_ASSERTION_TYPES` 与 `ASSERTION_FUNCS` 集合相等（模块内 assert）。
- 断言实现全部只读产品入口观测（HTTP/MCP/CLI）或产品自己导出的字节（STEP/STL/DXF/SVG）与仓库文档（D 类 ledger）；不调用内核 API。
- 每条 case 至少 1 个可执行断言；未知/拼错的 expect 键在 `load_cases` 阶段 fail-closed（v2 新增防呆）。

## 4. 容差表（与 v1 完全一致，未放宽）

| 断言 / 参数 | 容差 | 条数 | 依据 |
|---|---|---|---|
| `volume_rel_tol` | 1e-9 | 7 | 精确闭式（box/cylinder/布尔） |
| `volume_rel_tol` | 1e-6 | 51 | 闭式解默认（`gen_cases.DEFAULT_TOL`） |
| `volume_rel_tol` | 1e-5 | 2 | OCCT 真 B-Rep fillet |
| `volume_rel_tol` | 1e-4 | 7 | matrix `S4/S4b/S6b` 及 housing 解析链（文档记载 5.7e-5 误差） |
| `volume_rel_tol` | 1e-3 | 3 | Steiner fillet（default 16 段折线近似）、A08 等 |
| `volume_rel_tol` | 5e-3 | 1 | main_bore_r 参数扫描（文档记载 0.3%） |
| `volume_rel_tol` | 1e-2 | 2 | 20°/30° 斜孔体积增量（文档 -0.07%/-0.12%） |
| `roundtrip_rel_tol` | 1e-6 | 1 | STL 积分 vs 报告体积 |
| `angle.tol` | 0.1° | 1 | 拔模角 1.5°（WP-S5 修复后应 1.5） |
| `interference_volume.rel_tol` | 1e-3 / 1e-6 | 1 / 1 | π(98.5²−98²)·4 / 名义 0 |
| `mass.rel_tol` | 1e-3 | 1 | 400 cm³ × 7.85 g/cm³ = 3.14 kg |
| `min_distance.tol` | 1e-3 | 1 | 0.0 间隙 |
| `bbox_tol_mm` | 1e-6 mm | 1 | 100×80×50 box |

**冻结纪律**：容差已随语料冻结；此后任何容差/期望值改动必须新增 `case_change_records/` 条目并经 Lead 批准，否则视为作弊（GATE_S_SPEC §4.1、V3 §5.2-2）。

## 5. changes since v1（语料/断言/口径）

### 5.1 语料
- **恢复 3 条被删用例**（`C-AUDIT-M06-drawing-fast`、`C-AUDIT-M09-pmi-fast`、`C-AUDIT-D04-partname-fast`）：v1 冻结（`bd767e2`）后于 `b29d38f` 被删除且无 record，导致 v1 文件 lie 78（真实应为 81）、fast 结果 141→138、fast 覆盖 62/63→59/63。v2 从 `bd767e2` 原样恢复：`case_change_records/0001-restore-deleted-lie-cases.json`。
- 除此之外**零用例改动**：`git diff tools/gate_s/cases/` 仅 +86 行（3 条用例）。

### 5.2 断言/判定口径（instrument errata，`case_change_records/0002-instrument-v2-verdict-and-assertions.json`）
1. `status_matches` 支持 `"4xx|5xx"` 选言 → 38 处规格恢复可判定（修复前 `status_on_failure` 0/36、0/37 通过）。
2. `must_fail` 组合判定：干净 4xx+reason + 全部伴随断言通过 → PASS；2xx 内报错 → LIE；4xx 但不干净（旧快照仍在/缺 reason/状态不符）→ LIE；5xx/无 reason → UNKNOWN。
3. `explicit_refusal` 收紧为"4xx+机器可读 reason / MCP supported:false+reason"；5xx 不再算拒绝；S/A/R/D 的 positive 拒绝记 REFUSED，M 类记 UNKNOWN + `capability_refusal_m`，报告单列 `refused_m_class`，**永不计入 resolved_ratio**。
4. 弱断言加强：inertia 必须 6/9 元数值张量且（有 oracle 时）比对，否则 UNKNOWN；min_distance 必须与 `expect` 比对否则 UNKNOWN；mass 按 g/mg→kg 归一；audit_issue_count 无 min/max → UNKNOWN；未知 expect 键/无断言 case 在加载期报错；`absent_is_unknown` 只能降级"全 absent / repo_check"失败。
5. 报告口径：`fixed_ratio = pass/total`；`resolved_ratio = (pass + refused_non_M)/total`（M 类不解决）；新增 `hard_gate`（S 类 LIE>0 → 进程 exit 1）与 `counts_by_class`、`refused_m_class`；`tested_source_commit` 固定为 run 开始时 HEAD（并记录 `product_sources_dirty_at_start`）。
6. `coverage.py` 新增 `mode_aware_coverage`（fast 可执行引用覆盖 vs 静态引用覆盖）。

## 6. v1 / v2 两份基线各自用途（都保留，不覆盖）

| 文件 | 语料/判定 | 二进制来源 | 用途 |
|---|---|---|---|
| `report_baseline.json`（v1） | 165 条/138 结果/**lie=78**（文件值；删除 3 条后所得，真实冻结语料应为 81） | `0f8e5cc` 冻结二进制 `b1e4a392…`（default）/`1644606…`（occt），`stable_during_run=true` | **修复前基线**（历史对照，保留原文件不改） |
| `report_full.json`（v1） | 165 结果 / lie=93 | 同上 | 修复前 full 对照 |
| `report_baseline_v2.json` | 168 条/141 结果，四数+口径见文件 | v2 run 时快照二进制（sha256 记录在文件内，含 `stable_during_run`） | **修复后（W1）基线**，后续波次的对照起点 |
| `report_full_v2.json` | 168 结果 | 同上 | 修复后 full 对照 |

- v1 的"真实 lie=81"由本轮用 `target/gate_s_bin/0f8e5cc/` 冻结二进制 + 恢复后语料复测给出（证据见 `REWORK.md` §1），不是修改 v1 文件。
- v2 数字反映 master 已合入的 WP-S1/S5/S3/0.1/K3 修复，**低于 81 是修复的结果，不是删用例的结果**。

## 7. 冻结 tag 的生成方式（可复核）

冻结提交不落在 master 分支上（本轮红线：不 commit master；由 Lead 提交工作区）：

```bash
# 冻结树 = 当前 HEAD 树 + 冻结范围内的工作区改动
GIT_INDEX_FILE=target/freeze.index git read-tree HEAD
GIT_INDEX_FILE=target/freeze.index git add tools/gate_s docs/evidence/gate_s/FREEZE.md \
    docs/evidence/gate_s/case_change_records
tree=$(GIT_INDEX_FILE=target/freeze.index git write-tree)
commit=$(git commit-tree "$tree" -p HEAD -m "freeze(gate-s): baseline-v2 ...")
git tag gate-s/baseline-v2 "$commit"
```

复核：`git rev-parse gate-s/baseline-v2:tools/gate_s` 应与 Lead 提交后的 `git rev-parse HEAD:tools/gate_s` 一致（冻结期间 tools/gate_s 不再有任何改动）。

## 8. 复现

```bash
cargo build -j 1 -p aether-app
CARGO_TARGET_DIR=G:/newcad/target/occt-feat cargo build -j 1 -p aether-app --features occt
python tools/gate_s/run.py --fast --json docs/evidence/gate_s/report_baseline_v2.json
python tools/gate_s/run.py --full --json docs/evidence/gate_s/report_full_v2.json
```

`run.py` 退出码：S 类 LIE>0 → 1（硬门不通过，报告仍写出）；0 → 硬门通过。`--fast` 预算 360 s、`--full` 2400 s。
