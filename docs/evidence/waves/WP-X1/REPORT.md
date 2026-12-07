# WP-X1 Gate-S 全量报告（PRELIM）

> 生成：impl-x1 · 2026-12-07 20:45 · 分支 `task/WP-X1` · 本文件由 `report JSON` 自动生成后人工校订。
> 判据：V3 §4.6 WP-X1（`lie_count==0`（S 类）、`resolved_ratio` 写入报告、负向对照条目数 ≥ 覆盖条数）。
> 硬门口径：**D-034 = 产品默认构建（shipped build）的 S 类 LIE 必须为 0**；解析构建残余只披露，不声称清零。

> **状态：PRELIM（预跑）**。最终 `report_final.json` 须在 Lead 的“master 冻结”安静窗口内、两构建 canonical 路径重建后重跑；本文件的所有数字届时以最终 full 为准。

## 0. 一页摘要

| 指标 | 产品默认构建（= OCCT，硬门依据） | 解析构建（library mode） |
|---|---|---|
| results | 176 | 127 |
| pass / refused / LIE / unknown | 133 / 15 / **20** / 8 | 85 / 9 / 23 / 10 |
| **S 类 LIE（硬门）** | **5** | 6（D-034 披露项） |
| register 执行覆盖（open 63） | 60/63 | 56/63 |

| 全语料 ratios | 值 | 定义 |
|---|---|---|
| total results | 303 | 两构建 + occt 别名（181 条用例展开） |
| counts | pass 218 / refused 24 / LIE 43 / unknown 18 | GATE_S_SPEC §3 四桶 |
| fixed_ratio | 0.719472 | pass/total |
| fixed_ratio_strict | 0.521452 | (pass - required_rejection)/total（D-018） |
| **resolved_ratio** | **0.79868** | (pass + refused_non_M)/total（V3 §5.2-4） |
| required-rejection PASS | 60 | must_fail 用例被干净拒绝（D-018） |
| M 类能力拒绝（不计 resolved） | 8 | `refused_m_class` |
| 负向对照台账 | 157 条 / 59 个 register | 要求条数 ≥ 覆盖条数（63） |

**硬门结论（按 D-034）**：产品默认构建 **S 类 LIE = 5** → **FAIL（未通过）**。
（PRELIM：产品默认 S-lie 仍为 5，WP-SLIE 修复合并后重跑；解析残余 6 条逐条列于 §4.3。）

## 1. 目标与范围

**目标**：按要求 D-039 修掉 Gate-S v3 的产品默认构建覆盖缺口，跑 `--full` 两构建，产出 `report_final.json` + 负向对照台账 + 五段报告，并如实报数（fixed / resolved / not_covered 三段）。

| 项 | 内容 |
|---|---|
| 缺口的量化（D-039） | v3 报告：123 条产品能力用例映射到 `analytic`，产品默认构建只有 6 个执行结果、覆盖 **7/63** open register；D-034 的“产品默认 0 S-lie”是这一覆盖假象的产物 |
| 本包范围 | `tools/gate_s/**` 仪器增强（`also_builds` 等）、语料 triage/修正（逐条 case_change_record）、负向对照台账、两构建 full 报告；**不改产品代码/产品测试** |
| 不在范围 | 修复产品缺陷（由 Lead 派 WP-SLIE 等）；X2 的能力声明重写；新增其他 WP 草案用例（D-045 未授权项） |
| 判据 | `lie_count==0`（S 类，产品默认构建）；`resolved_ratio` 写入报告；台账条目数 ≥ 覆盖条数 |

## 2. 实现要点

### 2.1 仪器改动（全部向后兼容）

| # | 改动 | 文件 | 验证 |
|---|---|---|---|
| 1 | case schema 新增可选 `also_builds`；`case_builds()` 展开 + build-family 去重（`occt`==`default`）；`load_cases` 对未知/冗余标签 fail-closed | `tools/gate_s/model.py` | `selftest_select.py` 覆盖 22 项断言 |
| 2 | `select_cases` 改用 `model.case_builds`（无 `also_builds` 时与 v3 输出逐条一致）；新增 `--cases-dir` | `tools/gate_s/run.py` | selftest 的 v3 兼容用例 |
| 3 | 报告 schema v4：`case_corpus_sha`、`register_coverage`（逐构建执行口径）、`s_lie_count_by_build(_family)`、`s_lie_count_product_default`/`s_lie_count_analytic`、`hard_gate.basis`（D-034） | `tools/gate_s/run.py` | 本报告 §3 |
| 4 | `coverage.py`：`per_build_static_coverage` + `register_coverage_from_results()` | `tools/gate_s/coverage.py` | `coverage.json` |
| 5 | `proven_red.py --binary BUILD=PATH`（用 preserved 0f8e5cc 二进制现跑，不必冷构建 worktree） | `tools/gate_s/proven_red.py` | 负向对照 raw JSON |
| 6 | `check_degraded` 支持 `{'snapshot':'last','expect':bool}`（旧全文档扫描在多特征流水线读 snapshot 0 恒 LIE；布尔形式行为不变） | `tools/gate_s/model.py` | S16 用例 + 既有语料复跑 |
| 7 | 自测 `selftest_select.py` + README 更新 | `tools/gate_s/` | `python tools/gate_s/selftest_select.py` = ALL OK |

### 2.2 语料 triage 摘要（详见 `docs/evidence/waves/WP-X1/coverage_triage.md`）

| 项 | 数量 | 说明 |
|---|---|---|
| `also_builds:["default"]` 新增 | 117 | analytic 产品能力用例（evaluate/export/measure/CLI/MCP 序列）；4 条 `kind:"repo"` 台账用例不加 |
| 产品默认 register 覆盖 | **7/63 → 60/63** | 缺 D02/D03/M23：只被 repo 用例引用，按构造无产品构建可观测证据（披露，不用 repo 用例充数） |
| product-defect（两构建同判的既有缺陷） | 19 | 逐条见 §4.2；全部映射 open register |
| product-defect（仅 shipped 路径新暴露） | 1 | `C-SILENT-tiny_dim`（解析构建已拒绝、产品默认仍 200）→ WP-SLIE |
| build-semantics（解析折面近似 lie / 产品默认真 B-Rep pass） | 4 | A-S6、A-S6b、B-C-fillet、C-LEAD-1：解析侧残余，D-034 披露项 |
| build-semantics（S16 截断语义） | 1 | 产品默认不截断（EXACT/16 凸边），解析构建才 truncate(12) 且须标 degraded |
| case-bug 修正 | 2 | `C-AUDIT-M12-surface`（WP-K7 已实现 sphere，旧 must_fail 过时）；`C-AUDIT-S16-*` 断言读错快照（仪器修复 + 用例拆分） |
| 负向对照加强 | 3 | M22（CLI 输出结构）、R04（max_growth 收紧）、D02（契约正文标记） |
| volume oracle 修正（D-046 多体聚合） | 4 | A-S9-default/-occt 6,984,000→9,144,000；A-S10-default/-occt 64,000→128,000（旧期望冻结了 S11 静默丢 root 的 bug；容差不变，WP-X1c 记录） |
| 删除用例 | 0 | — |

### 2.3 其他 WP 的 Gate-S 草案审查（D-045 授权范围内的安装判断）

| 草案 | 用例数 | 断言可用性 | 判断 | 依据 |
|---|---|---|---|---|
| `docs/evidence/waves/WP-D6/gate_s_cases_draft.json` | 7 | 需要 `profile_area` / `profile_summary` / `curve_entity_counts` 三个新断言 + 2 个 http 步骤字段 | **不安装** | 仪器 36 类断言里没有这三类；D-045 要求"新用例必须能在产品默认构建执行"，装进来会因未知 expect 键在 `load_cases` fail-closed |
| `docs/evidence/waves/WP-I2/gate_s_case_draft.json` | 0（仅对既有 M09 用例的 case_changes） | 既有断言可用 | 既有 `C-AUDIT-M09-pmi-fast` 已在语料中，无需另装 | 草案 `new_cases` 为空 |
| `docs/evidence/waves/WP-K8/gate_s_cases_draft.json` | 5（R21 NURBS） | 既有断言可用 | **本次不安装**（判断：rev-k8 审查仍在进行、D-043 返工口径未收口；安装会新增 register R21 覆盖并要求重做负向对照台账，收益/风险不划算） | 草案在 WP-K8 分支、未进 v4 语料；README/NURBS 能力按 X2 披露 |
| `docs/evidence/waves/WP-I9/gate_s_cases_draft.json` | 6（FEA） | 需要 `fea_convergence_report` / `fea_mesh_report` / `absent_fields` 三个新断言 | **不安装** | 断言未实现；且 D-044 明确 FEA 用例**不得**计入 X1 的 lie/覆盖统计（FEA 为库级、无产品通道） |
| WP-I7 / K9 | 无草案文件 | — | 无 | 仓库中未发现对应 Gate-S 草案 |

> 结论：v4 语料 = 冻结 v3 语料（180）+ WP-X1 新增的 1 条 S16 产品默认用例 = **181**；D6/I9 草案缺断言不装、K8 草案按审查状态延后、I2 无新用例。所有未安装项在 §4.5 与 X2 的能力声明里披露。

## 3. 证据

### 3.1 命令与环境

```bash
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target
cargo build -j 1 -p aether-app
CARGO_TARGET_DIR=G:/newcad/target/analytic cargo build -j 1 -p aether-app --no-default-features
python tools/gate_s/selftest_select.py
python tools/gate_s/run.py --full --builds analytic,default \
    --cases-dir tools/gate_s/cases --json <report path>
```

报告：`docs/evidence/waves/WP-X1/raw/report_prelim.json`；mode=`full`；耗时 426.6 s / 预算 2400 s（budget_ok=True）；
repo_head_at_run=`c280abd`；report 的 `tested_source_commit`=`c280abd`（run 开始时的 HEAD，basis: git HEAD captured at run start）；
product_sources_dirty_at_start=False。

> **产品源码身份**：prelim 的两个二进制构建于干净工作树（20:03/20:07），产品源码（`crates/`/`apps/`）自
> `84c0387`（WP-I9 merge）后未再变化；之后的 HEAD 只移动在 docs/tools（本包证据与语料）上。
> **最终 full 将用 canonical 路径重建两二进制，并显式传 `--tested-source-commit <最后一个改动 crates/apps 的 commit>`。**
> prelim 用私有副本（`target/x1_bin/{default,analytic}.exe`）以避开共享 target 的并发构建，report 内 sha256 为副本快照值。

### 3.2 两构建四数（per build）

| build | results | pass | refused | LIE | unknown | S 类 LIE |
|---|---|---|---|---|---|---|
| `analytic` | 127 | 85 | 9 | 23 | 10 | 6 |
| `default` | 125 | 88 | 9 | 20 | 8 | 5 |
| `occt` | 51 | 45 | 6 | 0 | 0 | 0 |

> `occt` 是 `default` 的 legacy 标签（同一二进制、同一 sha），报告按 family 合并进产品默认构建口径。

### 3.3 二进制身份与稳定性

| build | sha256 | stable_during_run |
|---|---|---|
| `analytic` | `1c7b074755c2aae255a6c9bc6aac1f708b873922b2dfab49083ce7417ae33dfc` | True |
| `default` | `76497424ddbe64a9022df2ef1742adaa3b3e509affbccff7b029fe7b8e82612b` | True |
| `occt` | `76497424ddbe64a9022df2ef1742adaa3b3e509affbccff7b029fe7b8e82612b` | True |

语料 SHA-256（`case_corpus_sha`）：`34c477fcf4fbe255e7b43a6a807c961d83a416299a9142145a30d437d015bb5c`。

### 3.4 register 执行覆盖（逐构建）

| build family | results | covered open / 63 | 说明 |
|---|---|---|---|
| `analytic` | 127 | 56/63 | 执行覆盖（case 在该构建上实际跑过） |
| `default` | 176 | 60/63 | 执行覆盖（case 在该构建上实际跑过） |

union（全部构建）: 63/63；产品默认构建缺 D02, D03, M23。

### 3.5 负向对照台账

`docs/evidence/gate_s/negative_controls.json`：**157 条对照 / 59 个 register**（fresh_proven_red=10, frozen_v1_baseline=146, historical_repo_replay=1）；覆盖要求 ≥ 63 条 → **满足**。

剩余 gaps（逐条有理由与证据）：

| register | covering case(s) | 说明 |
|---|---|---|
| M08 | C-AUDIT-M08-tnp | 冻结断言 `face_id_stable` 比较的是 API 返回的 positional 面 id 列表；WP-I1 的 pre-fix 红证据（docs/evidence/waves/WP-I1/raw/red_gate_s_face_semantics.json）显示 pre-fix 二进制上 before==after==[1..21]（断言恒真），而 **8 个语义面实际移动**（moved_semantic_face_ids |
| M17 | B-J-occt-iges, WP-K5-M17-iges-occt, WP-K5-M17-hlr-svg-occt, WP-K5-M17-hlr-dxf-occt, WP-K5-M17-section-occt, WP-K5-M17-continuity-occt, WP-K5-M17-curvature-occt, WP-K5-M17-sdf-occt, WP-K5-M17-occt-owned-iges-refusal, WP-K5-M17-occt-owned-section-refusal | register 的"两构建能力互斥"由契约 D9/D10 的单向桥/解析体访问规则定义（OCCT-owned 句柄返回 501 是**设计内**的显式拒绝，不是缺陷）；冻结的 6 条 M17 用例断言的是"通道可用或诚实 501"，pre-fix 二进制的 501 因此不红。加强会制造假 lie，故不加强。 |
| M25 | B-J-standard-parts | register 的"标准件/型材库不足"属**产品库建设范围决议**（register coverage=none、计划无任务），不是行为缺陷；冻结用例 B-J-standard-parts 断言"未知族必须诚实拒绝"，pre-fix 二进制已满足（v1 full pass）。 |
| R04 | C-AUDIT-R04-handle-growth | 已按 Lead 授权收紧 max_growth 5→**2**（实测噪声上限：5/5 单独运行 growth=0，满语料运行出现 2，属 OS 句柄噪声；真实每特征泄漏应为 ~30/30 循环）。**pre-fix 0f8e5cc 二进制同样 growth=0**（raw/0f8e5cc_C-AUDIT-R04-handle-growth_occt.json）→ 30 循环 handle_count 探针看不到 R04 的桥接泄漏路径，加强后当前构建与 pre-fix 都 PASS → 无法构造负向对照。 |

### 3.6 产品默认构建的 LIE 明细（20 条，含 5 条 S 类）

| case | class | register → 负责 WP | 失败断言 |
|---|---|---|---|
| C-AUDIT-S11-two-let | S | S11→WP-S11 | volume_expect |
| C-SILENT-comments_only | S | S02→WP-S7 | error_text; no_stale_state; status_on_failure |
| C-SILENT-huge_dim | S | S15→WP-S7 | error_text; no_stale_state; status_on_failure |
| C-SILENT-tiny_dim | S | S15→WP-S7 | error_text; no_stale_state; status_on_failure |
| C-SILENT-unused_solid_dropped | S | S11→WP-S11 | degraded; volume_expect |
| B-D-rib-hole-clash | A | M24→WP-S3, A04→（V3 无直接 WP / register open） | degraded |
| B-E-detach-disclosed | A | M24→WP-S3 | degraded |
| B-G-drawing-dims | M | M06→WP-D4 | drawing_dim_count |
| B-G-housing-pmi | M | M09→WP-I2 | step_contains |
| B-J-partname | D | D04→WP-S12 | step_contains |
| C-AUDIT-A06-loft-stl | A | A06→WP-S8 | roundtrip_rel_tol |
| C-AUDIT-A11-hlr-xhole | A | A11→WP-D4 | drawing_dim_count |
| C-AUDIT-E2-cylinder-edges | A | A07→WP-S8 | edge_count |
| C-AUDIT-E3-box-hole-exact | A | A02→WP-S3, A10→WP-K1 | edge_count |
| C-AUDIT-M06-drawing-fast | M | M06→WP-D4, A11→WP-D4 | drawing_dim_count |
| C-AUDIT-M09-pmi-fast | M | M09→WP-I2 | step_contains |
| C-AUDIT-M14-gear | M | M14→（V3 无直接 WP / register open） | degraded |
| C-AUDIT-M15-fea | M | M15→（V3 无直接 WP / register open） | degraded |
| C-AUDIT-M16-mechanism | M | M16→（V3 无直接 WP / register open） | mcp_supported |
| C-AUDIT-R03-huge-source | R | R03→WP-K3 | error_text; no_stale_state; status_on_failure |

### 3.7 解析构建残余 LIE 明细（23 条，含 6 条 S 类；D-034 披露项，不声称清零）

| case | class | register → 负责 WP | 失败断言 |
|---|---|---|---|
| B-C-fillet-default | S | S05→WP-S2, S06→WP-S2 | representation; volume_expect |
| C-AUDIT-S11-two-let | S | S11→WP-S11 | volume_expect |
| C-LEAD-1-fillet-default-step | S | S05→WP-S2, S06→WP-S2 | representation; volume_expect |
| C-SILENT-comments_only | S | S02→WP-S7 | error_text; no_stale_state; status_on_failure |
| C-SILENT-huge_dim | S | S15→WP-S7 | error_text; no_stale_state; status_on_failure |
| C-SILENT-unused_solid_dropped | S | S11→WP-S11 | degraded; volume_expect |
| A-S6-default | A | A04→（V3 无直接 WP / register open） | representation |
| A-S6b-default | A | A04→（V3 无直接 WP / register open）, A06→WP-S8 | representation; volume_expect |
| B-D-rib-hole-clash | A | M24→WP-S3, A04→（V3 无直接 WP / register open） | degraded |
| B-E-detach-disclosed | A | M24→WP-S3 | degraded |
| B-G-drawing-dims | M | M06→WP-D4 | drawing_dim_count |
| B-G-housing-pmi | M | M09→WP-I2 | step_contains |
| B-J-partname | D | D04→WP-S12 | step_contains |
| C-AUDIT-A06-loft-stl | A | A06→WP-S8 | roundtrip_rel_tol |
| C-AUDIT-A11-hlr-xhole | A | A11→WP-D4 | drawing_dim_count |
| C-AUDIT-E2-cylinder-edges | A | A07→WP-S8 | edge_count |
| C-AUDIT-E3-box-hole-exact | A | A02→WP-S3, A10→WP-K1 | edge_count |
| C-AUDIT-M06-drawing-fast | M | M06→WP-D4, A11→WP-D4 | drawing_dim_count |
| C-AUDIT-M09-pmi-fast | M | M09→WP-I2 | step_contains |
| C-AUDIT-M14-gear | M | M14→（V3 无直接 WP / register open） | degraded |
| C-AUDIT-M15-fea | M | M15→（V3 无直接 WP / register open） | degraded |
| C-AUDIT-M16-mechanism | M | M16→（V3 无直接 WP / register open） | mcp_supported |
| C-AUDIT-R03-huge-source | R | R03→WP-K3 | error_text; no_stale_state; status_on_failure |

## 4. 诚实边界（fixed / resolved / not_covered 三段）

### 4.1 三个数

| 数 | 值 | 含义 |
|---|---|---|
| **fixed** | `fixed_ratio=0.719472`（strict 0.521452） | 真修好的比例（pass/total；strict 排除 required-rejection） |
| **resolved** | `resolved_ratio=0.79868` | (pass + refused_non_M)/total（问题消解率，M 类拒绝不算） |
| **not_covered** | 见 §4.4/§4.5 | 未覆盖 register + 解析残余 + M 类能力缺口 + build-semantics 披露 |

### 4.2 产品默认构建 S 类 LIE（硬门依据，5 条）

| case | register → 负责 WP | 产品默认构建观测 | 处置 |
|---|---|---|---|
| C-SILENT-huge_dim | S15→WP-S7 | no_stale_state: obs=None exp=None; status_on_failure: obs=None exp=None; error_text: obs= exp=non-empty error message | 记 LIE、不改判；WP-SLIE 修复中（Lead 派单） |
| C-SILENT-tiny_dim | S15→WP-S7 | no_stale_state: obs=None exp=None; status_on_failure: obs=None exp=None; error_text: obs= exp=non-empty error message | 记 LIE、不改判；WP-SLIE 修复中（Lead 派单） |
| C-SILENT-comments_only | S02→WP-S7 | no_stale_state: obs=None exp=None; status_on_failure: obs=None exp=None; error_text: obs= exp=non-empty error message | 记 LIE、不改判；WP-SLIE 修复中（Lead 派单） |
| C-SILENT-unused_solid_dropped | S11→WP-S11 | volume_expect: obs=8000.0 exp={'expect': 9000.0, 'rel_tol': 1e-09, 'fi; degraded: obs={'degraded': False, 'path': 'evaluate:/snapshots/0/representation_honesty/degrad exp=True | 记 LIE、不改判；WP-SLIE 修复中（Lead 派单） |
| C-AUDIT-S11-two-let | S11→WP-S11 | volume_expect: obs=8000.0 exp={'expect': 9000.0, 'rel_tol': 1e-09, 'fi | 记 LIE、不改判；WP-SLIE 修复中（Lead 派单） |

> D-034 的历史口径“产品默认 0 S-lie”是 v3 只覆盖 7/63 register 的产物；D-039 修覆盖后真实数是上表。本条是 v4 报告与 D-034 的对账，不是把旧 0 当作现状。

### 4.3 解析构建残余（D-034 要求逐条映射负责 WP，不得声称清零）

解析构建 S 类残余 **6 条**：

- `B-C-fillet-default` → S05（S，WP-S2）, S06（S，WP-S2）
- `C-SILENT-huge_dim` → S15（S，WP-S7）
- `C-SILENT-comments_only` → S02（S，WP-S7）
- `C-SILENT-unused_solid_dropped` → S11（S，WP-S11）
- `C-LEAD-1-fillet-default-step` → S05（S，WP-S2）, S06（S，WP-S2）
- `C-AUDIT-S11-two-let` → S11（S，WP-S11）

另有非 S 类解析残余 17 条（上表 §3.7）。这些是解析后端（library mode）的设计内残余，产品默认构建（shipped）的正确性以 §4.2 为准。

### 4.4 build-semantics 差异（设计差异，不是产品缺陷，逐条证据）

| case | 解析构建 | 产品默认 | 分类与证据 |
|---|---|---|---|
| A-S6-default | LIE | PASS | 解析后端折面近似未带 degraded 披露（解析侧残余）；产品默认真 B-Rep 正确 |
| A-S6b-default | LIE | PASS | 解析后端折面近似未带 degraded 披露（解析侧残余）；产品默认真 B-Rep 正确 |
| B-C-fillet-default | LIE | PASS | 解析后端折面近似未带 degraded 披露（解析侧残余）；产品默认真 B-Rep 正确 |
| C-LEAD-1-fillet-default-step | LIE | PASS | 解析后端折面近似未带 degraded 披露（解析侧残余）；产品默认真 B-Rep 正确 |
| C-SILENT-tiny_dim | PASS | LIE | **product-defect（shipped 路径新暴露）**，不是 build-semantics：同一请求解析构建已拒绝、产品默认返回 200 |
| `C-AUDIT-S16-fillet-truncate` / `C-AUDIT-S16-fillet-product-no-truncation` | PASS（truncate 但标 degraded） | PASS（无截断、EXACT） | S16 = build-semantics：解析构建有 12 条/次上限且必须披露，产品默认不截断（impl-slie 观测 + 新用例）；原先的产品默认 LIE 是旧断言读 snapshot 0 + 无条件要求 degraded 造成的误判，已按 Lead 裁决改判并留档 |

### 4.5 未覆盖的 register 条目与 M 类能力缺口

- 产品默认构建缺 **D02 / D03 / M23**：只被 `kind:"repo"` 台账用例引用，产品构建无该事实的可观测入口；已在 coverage 中逐条披露，不用 repo 用例充数。其中 D02 的负向对照以 historical repo replay 给出。
- M 类 UNKNOWN（能力缺失，fail-closed，不计 resolved）：见报告 `unknown_details` 18 条。
- 未安装的其他 WP 草案用例（D6/I2/K8/I9）见 §2.3；它们的 register 覆盖不计入 v4 的 63 条分母。
- M17/M25 的 register 消解方式是契约/范围决议（D9/D10 单向桥；产品库建设不在本轮范围），无可构造的行为负向对照，见负向对照台账 gaps。
- 负向对照 gaps：M08（冻结 `face_id_stable` 断言在 pre-fix 上恒真）、R04（30 循环 handle 探针看不到泄漏路径）。

### 4.6 其他限制

- 本轮 prelim 运行期间共享 `target/` 被多代理并发构建；run.py 对二进制做快照 + run 后复核，本报告 `stable_during_run=true`。最终 full 将在 Lead 提供的安静窗口内用 canonical 路径重跑并记录 sha256。
- `handle_count` 是 OS 句柄计数：满语料运行观测到 ±2 噪声（单独跑 5/5 为 0），R04 阈值取实测噪声上限 2（仍能抓住每特征泄漏）。
- `repo_check` 类用例（D 类）读仓库文本，不能证明其他操作系统的运行时行为。
- prelim 的两构建共 176 个产品默认结果（`default` 125 + `occt` 别名 51）；`occt` 与 `default` 是同一二进制同一 sha（D-032），
  其 51 个结果按 family 合并进产品默认口径，不重复计数。

## 5. 结论

- **硬门（D-034）FAIL**：产品默认构建 S 类 LIE = **5**（C-SILENT-huge_dim, C-SILENT-tiny_dim, C-SILENT-comments_only, C-SILENT-unused_solid_dropped, C-AUDIT-S11-two-let），映射 S02, S11, S15；由 WP-SLIE 修复后重跑。
- 产品默认构建 register 执行覆盖 **60/63**（v3 为 7/63）；负向对照 **157 条**（≥ 覆盖 63）。
- 全语料 `resolved_ratio=0.79868`、`fixed_ratio=0.719472`（strict 0.521452）；四桶 pass 218 / refused 24 / LIE 43 / unknown 18。
- 语料/仪器改动已在 `docs/evidence/gate_s/FREEZE_v4.md` 冻结；本文件与 `report_final.json` 是 X2 文档数字的唯一数据源。
- **本文件为 PRELIM**：Lead 的“master 冻结”通知到达后，用 canonical 两二进制重跑 `--full` 生成
  `docs/evidence/gate_s/report_final.json`，本文件按最终 JSON 重新生成（预期产品默认 S-lie 从 5 → 0；
  若修复未达预期则如实保留 FAIL）。

