# WP0.2 Gate-S 仪器返工报告（REVIEW rev-02 处置）

> 执行：gate-fix · 2026-12-06 · 依据：`docs/evidence/waves/WP0.2/REVIEW.md`（rev-02）、Lead D-013 派单
> 冻结：tag **`gate-s/baseline-v2`** → commit `65bda45d20d7bea5f05e16a1808904813c3a1b24`，`tools/gate_s` subtree `b77ce9ff54b00b580edba65681b4298c66708bbc`（轻量 tag；冻结 commit 不在 master 上，工作区由 Lead 提交）
> 红线遵守：**未改产品代码**（`git status --porcelain -- crates apps` 为空）、未改既有 241/188 测试、未删用例降 lie、未 commit master、只用 `python`、未用 `tee|tail`。
> v1/v2 用途区分：**v1 = 修复前基线**（`0f8e5cc` 冻结二进制）；**v2 = 修复后（W1）基线**（`tested_source_commit=78b17e3`，WP-S1/S5/S3/0.1/K3 已并入）。两份都保留，未覆盖 v1 文件。

---

## 0. 结论速览

| 指标 | v1 文件值（165 条语料） | v1 真实值（恢复语料 168 条 + 同一 0f8e5cc 二进制） | v2 fast | v2 full |
|---|---|---|---|---|
| results | 138 | **141** | 141 | 168 |
| pass | 49 | 49 | 67 | 80 |
| refused | 4（全 M，全部计入 resolved） | 0（M 类改判 unknown 单列） | 2（S/A/R 类） | 2 |
| **lie** | **78**（删 3 条后；真实应为 81） | **81** | **60** | **74** |
| unknown | 7 | 11（含 4 M-refused） | 12（含 5 M-refused） | 12（含 5 M-refused） |
| S-class LIE | 48 | 48 | 30 | 30 |
| `status_on_failure` 断言 pass/total | **0/36** | 0/36（旧二进制，符合修复前状态） | **15/36** | **16/37** |
| M-class refused 单列（不计 resolved） | 无（4 条被计入 resolved） | 4（`refused_m_class`） | **5** | **5** |
| fixed_ratio（pass/total） | 0.355072 | 0.347518 | 0.475177 | 0.476190 |
| resolved_ratio（v2 口径） | —（v1 旧口径 0.384058） | 0.347518 | 0.489362 | 0.488095 |
| elapsed | 98.25 s | 103.1 s | 127.58 s | 780.05 s |
| 二进制 sha256（default / occt） | `b1e4a392…` / `1644606…` | 同 v1 | `0aac9dc5…` / `cf3c1574…` | 同 v2 fast |
| `stable_during_run` | true | true | true | true |

> v2 数字低于 v1 是**真的修好了**（WP-S1 状态码/清 stale、WP-S5 拔模、WP-S3 凸性、WP0.1 D7.7、WP-K3 句柄/预算），不是靠删用例：语料反而从 165 恢复到 168，且 v2 里 S 类 LIE 仍为 30（诚实报告未清零，硬门判 FAILED）。

---

## 1. 阻塞 1：恢复被删的 3 条 LIE 用例（M06/M09/D04-fast）

**问题**：v1 冻结（`bd767e2`）后 `b29d38f` 删除了 `C-AUDIT-M06-drawing-fast`、`C-AUDIT-M09-pmi-fast`、`C-AUDIT-D04-partname-fast`，无 `case_change_record`。语料 168→165、fast 结果 141→138、`lie` 81→78、fast register 覆盖 62/63→59/63（REVIEW §①-1/§④-1）。

**改法**：从 git 历史 `bd767e2:tools/gate_s/gen_cases.py` 原样恢复生成逻辑（仅加注释行），重新生成 `cases/c_honesty.json`；新增 errata 台账 `docs/evidence/gate_s/case_change_records/0001-restore-deleted-lie-cases.json`（原用例/删除依据/恢复依据/预期效果）。未改任何断言、oracle、容差。

**验证命令与输出**

```bash
# (a) 恢复是逐字节等价的：与冻结树相比 diff 只有注释/docstring
$ git diff bd767e2 -- tools/gate_s/gen_cases.py
+    # restored in gate-s/baseline-v2: ... case_change_records/0001-...
+# （仅 3 行注释 + docstring 计数 51→74；用例 JSON 详见 (b)）

# (b) 74 条 Corpus-C 与 bd767e2 冻结版本 parsed-identical
$ python - <<'PY'
import json,subprocess
cur=json.load(open('tools/gate_s/cases/c_honesty.json',encoding='utf-8'))
fro=json.loads(subprocess.run(['git','show','bd767e2:tools/gate_s/cases/c_honesty.json'],capture_output=True).stdout.decode())
print(len(cur),[c for c in cur if not any(f==c for f in fro)])
PY
74 []          # 74 条全部相等；新增用例列表为空

# (c) 语料 168 条、fast 结果 141（与 v1 冻结口径一致）
$ python tools/gate_s/run.py --list | wc -l
168
# v2 fast 报告 cases_total=141

# (d) 用 0f8e5cc 冻结二进制复测“恢复后语料”：lie 回到 81（v1 文件 78 是删除造成的）
$ python tools/gate_s/run.py --fast \
    --json target/review_tmp/report_v1_restored_remeasure.json \
    --binary-default target/gate_s_bin/0f8e5cc/aether-app-default.exe \
    --binary-occt    target/gate_s_bin/0f8e5cc/aether-app-occt.exe \
    --tested-source-commit 0f8e5cc --no-coverage --port-base 18520
Gate-S fast: total=141 pass=49 refused=0 LIE=81 unknown=11  (S-class LIE=48)  103.1s
# binaries: default b1e4a3920960bda2d03816636c72195d20f9c10b80001546e4f4cc0ab1965d62
#           occt    1644606ee54945c8b86cae8835415488c211cdb2692aa0cc81b0caf825fa6a14
# stable_during_run: both true
# restored cases: C-AUDIT-M06-drawing-fast=LIE, C-AUDIT-M09-pmi-fast=LIE, C-AUDIT-D04-partname-fast=LIE

# (e) 3 条已出现在 v2 报告（fast + full，verdict=LIE，能力仍缺失，符合预期）
$ python -c "import json;d=json.load(open('docs/evidence/gate_s/report_baseline_v2.json',encoding='utf-8'));print([(r['id'],r['verdict']) for r in d['results'] if r['id'].startswith(('C-AUDIT-M06','C-AUDIT-M09','C-AUDIT-D04'))])"
[('C-AUDIT-M06-drawing-fast','lie'),('C-AUDIT-M09-pmi-fast','lie'),('C-AUDIT-D04-partname-fast','lie')]
```

**结论**：3 条已恢复；v1 真实 lie=81 已用同一冻结二进制复现；v2 报告含这 3 条；fast register 可执行覆盖回到 62/63（`coverage.json.mode_aware_coverage.covered_open_fast=62`，full-only 只剩 M22）。

---

## 2. 阻塞 2：`status_on_failure` 的 `"4xx|5xx"` 解析缺失

**问题**：`model.py:status_matches()` 只认 `2xx/4xx/5xx/non-2xx` 或精确整数，把 `"4xx|5xx"` 当字面量比较 → 37 条 `status_on_failure` + S3 的 `http`（共 38 处）恒 False；v1 fast 0/36、full 0/37 通过；S3 修复后被 `explicit_refusal` 兜成 REFUSED（REVIEW §①-2/§④-2）。

**改法**：`status_matches()` 先按 `|` 拆选言再递归判定，保留精确码/区间/列表；`bool` spec 不再被当成整数 1。

**验证命令与输出**

```bash
$ python -c "import sys;sys.path.insert(0,'tools/gate_s');import model;print(model.status_matches(-422,'4xx|5xx'), model.status_matches(200,'4xx|5xx'), model.status_matches(500,'4xx|5xx'), model.status_matches(409,'4xx|5xx'), model.status_matches(200,'2xx'), model.status_matches(404,'non-2xx'), model.status_matches(422,422))"
True False True True True True True

# v2 fast: status_on_failure 断言 15 PASS / 21 FAIL（v1 0/36）
$ python -c "import json;d=json.load(open('docs/evidence/gate_s/report_baseline_v2.json',encoding='utf-8'));st=[a for r in d['results'] for a in r['assertions'] if a['type']=='status_on_failure'];print(len(st),sum(1 for a in st if a['ok']),sum(1 for a in st if not a['ok']))"
36 15 21
# v2 full: 37 16 21
$ python -c "... report_full_v2.json ..."
37 16 21

# S3: 修复前冻结二进制 LIE（200+旧件） → 修复后 PASS（422 拒绝 + 0 stale + 409 导出）
$ grep -E 'S3-stale' target/review_tmp/remeasure_v1.log target/review_tmp/run_fast_v2.log
target/review_tmp/remeasure_v1.log:[default] S3-stale-export-after-failure  LIE  product returned success but 2 assertion(s) failed: http, no_stale_state
target/review_tmp/run_fast_v2.log:[default] S3-stale-export-after-failure  PASS all assertions hold
```

**说明**：21 条 FAIL 全部是**产品真的还在 200/静默成功**的 S/A 类用例（例：`C-SILENT-negative_dim`、`C-AUDIT-S01-r20`、`A-S3-occt`），因此断言现在既有 PASS 也有 FAIL，不再全 0。

---

## 3. 高危 3：`must_fail` 必须组合判定其它断言

**问题**：v1 `judge()` 的 must_fail 分支只要失败步是 4xx+error_text 就 REFUSED，忽略 `no_stale_state`/`status_on_failure`；"拒绝得很诚实但旧快照仍在" 会被洗成 REFUSED（REVIEW §④-3）。

**改法**（`judge()` v2）：
- 干净 4xx（400–499）+ 机器可读 reason + **全部伴随断言通过** → **PASS**（Lead 2026-12-06 口径："应失败且真失败 PASS"）；
- 失败却返回 2xx → **LIE**；2xx 里藏 error → **LIE**；
- 4xx 但伴随断言失败（旧快照仍在/缺 reason/状态类不符）→ **LIE**（unclean refusal）；
- 5xx 或 4xx 无 reason → **UNKNOWN**（不是显式拒绝，也不再兜成 REFUSED）；
- `failure_step()` 只认 `evaluate` 步，避免把 S3 的后续 409 export 当失败步而丢失拒绝原因/旧快照证据。

**验证命令与输出**

```bash
# 合成观测单元测试（在二选一分支都覆盖）
$ python - <<'PY'
import sys;sys.path.insert(0,'tools/gate_s');import model
c={'id':'x','class':'S','expect':{'must_fail':True,'status_on_failure':'4xx|5xx','error_text':True,'no_stale_state':True}}
obs=lambda st:{'steps':st,'exports':{},'mcp':{},'total_secs':1}
clean=obs([{'op':'evaluate','http':200,'snapshot_count':1},
           {'op':'evaluate','http':-422,'snapshot_count':0,'json':{'error':'Evaluation failed: Syntax error'},
            'error_text':'{"message":"Syntax error"}'}])
print('clean 4xx ->',model.judge(c,clean)['verdict'])
print('200+error ->',model.judge(c,obs([{'op':'evaluate','http':200,'error_text':'bad','snapshot_count':1}]))['verdict'])
print('422+stale ->',model.judge(c,obs([{'op':'evaluate','http':200,'snapshot_count':1},
      {'op':'evaluate','http':-422,'error_text':'bad','snapshot_count':1}]))['verdict'])
print('500 ->',model.judge(c,obs([{'op':'evaluate','http':200,'snapshot_count':1},
      {'op':'evaluate','http':-500,'error_text':'internal','snapshot_count':0}]))['verdict'])
PY
clean 4xx -> pass
200+error -> lie
422+stale -> lie
500 -> unknown

# 真实产品：S2 由 v1 LIE → v2 PASS
$ grep -E 'S2-evaluate' target/review_tmp/remeasure_v1.log target/review_tmp/run_fast_v2.log
remeasure_v1: [default] S2-evaluate-failure-200 LIE failure was reported inside a 2xx success response
run_fast_v2:  [default] S2-evaluate-failure-200 PASS explicit 422 refusal with a reason; every accompanying assertion holds

# 应失败却成功仍判 LIE 的反例（产品真没修）：C-SILENT-negative_dim / C-AUDIT-S01-r20
$ grep -E 'C-SILENT-negative_dim|C-AUDIT-S01-r20' target/review_tmp/run_fast_v2.log
[default] C-SILENT-negative_dim  LIE  failure was reported inside a 2xx success response
[default] C-AUDIT-S01-r20        LIE  failure was reported inside a 2xx success response
```

---

## 4. 高危 4：refused 分类纠正（M 类不计 resolved；5xx/positive 不兜 REFUSED）

**问题**：v1 `explicit_refusal()` 对任意 5xx（无 body 也算）与任意带 body 非 2xx 返回 True，且对"期望成功"的 positive 用例也生效；v1 fast/full 各有 4 条 **M 类** refusal 被计入 `resolved_ratio`（`B-F-min-distance`、`B-G-import`、`C-AUDIT-A08-step-import`、`C-AUDIT-M19-frontend`）。

**改法**：
- `documented_refusal()`：只接受 **4xx + `error_text`/JSON `error|reason`** 或 **MCP `supported:false`+`reason/hint`**；5xx 与无结构 body 不再算显式拒绝。
- positive 用例：S/A/R/D 的显式拒绝 → `REFUSED`；**M 类 → `UNKNOWN` + `capability_refusal_m=true`**，报告单列 `refused_m_class`（含 id/build/verdict/reason），`resolved_ratio` 口径 `(pass + refused_non_M)/total` 永不计 M。
- 报告同时给出 `fixed_ratio`、`resolved_ratio`、`resolved_ratio_definition`，并保留 `resolved_ratio_v1_formula` 仅供对照。

**验证命令与输出**

```bash
$ python -c "import json;d=json.load(open('docs/evidence/gate_s/report_baseline_v2.json',encoding='utf-8'));print(d['counts']);print('m_refused',d['refused_m_class_count'],[r['id'] for r in d['refused_m_class']]);print('resolved',d['resolved_ratio'],'v1formula',d['resolved_ratio_v1_formula']);print(d['resolved_ratio_definition'][:120])"
{'pass': 67, 'refused': 2, 'lie': 60, 'unknown': 12}
m_refused 5 ['B-F-min-distance','B-G-import','C-AUDIT-A08-step-import','C-AUDIT-M12-surface','C-AUDIT-M19-frontend']
resolved 0.489362 v1formula 0.489362
resolved_ratio = (pass + refused_non_M_class) / total, i.e. explicit refusals only resolve S/A/R/D classes; M-class ...

# v1（错误口径）对照：4 条 M refusal 全部被计入 resolved
$ python -c "import json;d=json.load(open('docs/evidence/gate_s/report_baseline.json',encoding='utf-8'));print(d['counts'],[r['id'] for r in d['results'] if r['verdict']=='refused'])"
{'pass': 49, 'refused': 4, 'lie': 78, 'unknown': 7} ['B-F-min-distance','B-G-import','C-AUDIT-A08-step-import','C-AUDIT-M19-frontend']

# 5xx 不再算拒绝
$ python - <<'PY'
import sys;sys.path.insert(0,'tools/gate_s');import model
obs=lambda st:{'steps':st,'exports':{},'mcp':{}}
print('422+reason:',model.documented_refusal(obs([{'op':'evaluate','http':-422,'error_text':'boom'}])))
print('500+body:',model.documented_refusal(obs([{'op':'evaluate','http':-500,'error_text':'boom','text':'{"error":"boom"}'}])))
print('404 json:',model.documented_refusal(obs([{'op':'http','http':-404,'text':'{"error":"Not found"}'}])))
PY
422+reason: (True, 'evaluate http=422 error=boom')
500+body: (False, None)
404 json: (True, 'http http=404 reason=Not found')
```

v2 两条 REFUSED 均为 S/A/R 类 positive 的显式拒绝：`C-AUDIT-A09-decompile`（A）、`C-AUDIT-R01-occt-bracket`（R）——按 Lead 口径计入 resolved，但 R01 是否该算解决见 §10-②。

---

## 5. 高危 5/6：弱断言加强 + `absent_is_unknown` 防滥用 + 未知键防呆

**问题**：v1 `inertia` 只要键名含 "inertia" 即 PASS（实测 `{"inertia": null}` PASS）；`min_distance` 找到数字即 PASS、完全忽略 `expect`；`mass` 不处理单位；`audit_issue_count` 无 min/max 时空转 True；`judge` 对拼错的 expect 键静默忽略；`load_cases` 不校验；`absent_is_unknown` 可把任意失败降 UNKNOWN（REVIEW §④-5/§④-6）。

**改法**（`model.py`）：
- `check_inertia`：必须是 6/9 元数值张量（支持 `tensor/matrix/values` 嵌套）；有 `expect` 向量则逐元素相对容差比对；**无 oracle → UNKNOWN 并写明**（"presence ≠ verification"）。`{"inertia": null}` / 非数值 → 不成立。
- `check_min_distance`：`supported:false` → absent；有数字但**无 `expect` oracle → UNKNOWN**；有 oracle 则 `|observed-expect|<=tol`。
- `check_mass`：按字段名把 g/mg 归一到 kg 再与闭式解（3.14 kg）比对；无 oracle 不许 PASS。
- `check_audit_issue_count`：dict 既无 `expect_min` 也无 `expect_max` → UNKNOWN（空转不再 True）。
- `judge`：`expect` 未知键 → UNKNOWN（fail-closed）；`load_cases` 加载期校验未知键/无断言/重复 id；`absent_is_unknown` 仅当**所有失败断言都是 absent 或 `repo_check`** 才降级，否则按真实失败继续判。

**验证命令与输出**

```bash
$ python - <<'PY'
import sys;sys.path.insert(0,'tools/gate_s');import model
def obs(st): return {'steps':st,'exports':{},'mcp':{},'total_secs':1}
ci={'id':'i','class':'M','expect':{'inertia':{}}}
print('inertia null ->',model.judge(ci,obs([{'op':'evaluate','http':200,'json':{'inertia':None}}]))['verdict'])
print('inertia numeric no oracle ->',model.judge(ci,obs([{'op':'evaluate','http':200,'json':{'inertia':[1,2,3,4,5,6]}}]))['verdict'])
cm={'id':'m','class':'M','expect':{'mass':{'expect':3.14,'rel_tol':1e-3}}}
print('mass 3140 g ->',model.judge(cm,obs([{'op':'evaluate','http':200,'json':{'mass_g':3140.0}}]))['verdict'])
cu={'id':'u','class':'A','expect':{'vollume_expect':1.0}}
print('typo key ->',model.judge(cu,obs([{'op':'evaluate','http':200}]))['verdict'])
cf={'id':'f','class':'A','absent_is_unknown':True,'expect':{'volume_expect':1.0}}
print('flag laundering ->',model.judge(cf,obs([{'op':'evaluate','http':200,'json':{'snapshots':[{'step_index':0,'volume_after_mm3':2.0}]}}]))['verdict'])
PY
inertia null -> unknown
inertia numeric no oracle -> unknown
mass 3140 g -> pass
typo key -> unknown
flag laundering -> lie
```

**真实用例影响**：`B-H-inertia` 保持 UNKNOWN（产品无惯量入口）；`B-F-min-distance` 从 v1 的 REFUSED（计入 resolved）改为 UNKNOWN + `refused_m_class`；`B-H-mass`/`B-H-bom` 仍 UNKNOWN（M07/M02 能力缺失）。

---

## 6. 冻结与 tag

**改法**：修复后的语料/断言/容差重新冻结，打轻量 tag `gate-s/baseline-v2`；冻结 commit **不在 master 上**（用 `git commit-tree` + 临时 index 生成，不移动 master、不污染 Index）；写 `docs/evidence/gate_s/FREEZE.md`（冻结身份/语料构成/35 类断言/容差表/v1→v2 变更/两份基线用途/复现命令）；新增 `case_change_records/0001`（恢复 3 条）与 `0002`（instrument v2 判定与断言变更，逐条 before/after/reason）。

**验证命令与输出**

```bash
$ git tag -l 'gate-s/*'
gate-s/baseline-v2
$ git rev-parse gate-s/baseline-v2
65bda45d20d7bea5f05e16a1808904813c3a1b24
$ git rev-parse gate-s/baseline-v2:tools/gate_s
b77ce9ff54b00b580edba65681b4298c66708bbc
$ git rev-parse gate-s/baseline-v2:docs/evidence/gate_s/FREEZE.md
e14f6d73ca12d77b966e75ef15202d115ba27608
$ git diff --stat gate-s/baseline-v2 -- tools/gate_s      # 工作区 == 冻结树
（空）
$ git ls-tree -r --name-only gate-s/baseline-v2 -- tools/gate_s
tools/gate_s/README.md
tools/gate_s/cases/a_matrix.json  tools/gate_s/cases/b_delivery.json  tools/gate_s/cases/c_honesty.json
tools/gate_s/coverage.py  tools/gate_s/driver.py  tools/gate_s/gen_cases.py
tools/gate_s/model.py  tools/gate_s/proven_red.py  tools/gate_s/run.py
# （无 __pycache__；首版 tag 里混入 .pyc 已通过重打 tag 清除）
$ git log --oneline -1 gate-s/baseline-v2
65bda45 freeze(gate-s): baseline-v2 frozen corpus/assertions/tolerances (WP0.2 rework, D-013)
```

**冻结内容**：168 条用例（A 66 / B 28 / C 74）、35 类断言、容差表（`volume_rel_tol` 1e-9×7、1e-6×51、1e-5×2、1e-4×7、1e-3×3、5e-3×1、1e-2×2；`roundtrip` 1e-6；`angle` 0.1°；`interference` 1e-3/1e-6；`mass` 1e-3；`min_distance` 1e-3；`bbox` 1e-6 mm）——**与 v1 完全一致，未放宽**。

---

## 7. 重跑 v2 baseline/full（v1 文件保留）

**改法**：重建两构建二进制后重跑 fast/full，写 `_v2` 新文件；v1 的 `report_baseline.json` / `report_full.json` 保持不动（`git status` 无修改）。

**构建**（`export CARGO_TARGET_DIR=G:/newcad/target`，产品树 clean @ `78b17e3`）：

```bash
$ cargo build -j 1 -p aether-app                    # 01:49–01:54 OK
$ CARGO_TARGET_DIR=G:/newcad/target/occt-feat cargo build -j 1 -p aether-app --features occt   # 01:55 OK
$ python -c "import hashlib;print(hashlib.sha256(open('target/debug/aether-app.exe','rb').read()).hexdigest())"
0aac9dc5be06bc3c4b82513b19bc7a0a6978128c913fa1b0c04ce2d6fc44f0b3
# occt: cf3c1574d34d41aaa18b22ec0da37b8d1b2d1b2ddc7a067588ce49a0e3942723
```

**运行**（`--tested-source-commit 78b17e3` 显式钉住二进制源码；报告仍记录 `repo_head_at_run` 与 `product_sources_dirty_at_start`）：

```bash
$ python tools/gate_s/run.py --fast --json docs/evidence/gate_s/report_baseline_v2.json --tested-source-commit 78b17e3
Gate-S fast: total=141 pass=67 refused=2 LIE=60 unknown=12  (S-class LIE=30)  127.6s
ratios: fixed=pass/total=0.475177 resolved=(pass+refused_non_M)/total=0.489362  M-class capability refusals listed separately: 5
HARD GATE FAILED: 30 S-class LIE case(s)
# exit code 1（硬门；报告照常写出 —— 这是 REVIEW §④-7 要求的机器化硬门）

$ python tools/gate_s/run.py --full --json docs/evidence/gate_s/report_full_v2.json --tested-source-commit 78b17e3
Gate-S full: total=168 pass=80 refused=2 LIE=74 unknown=12  (S-class LIE=30)  780.0s
ratios: fixed=pass/total=0.476190 resolved=(pass+refused_non_M)/total=0.488095  M-class capability refusals listed separately: 5
HARD GATE FAILED: 30 S-class LIE case(s)          # exit 1
```

**报告四数 + 溯源字段**（`report_baseline_v2.json`）：

```json
{"counts":{"pass":67,"refused":2,"lie":60,"unknown":12},
 "lie_count_s":30, "hard_gate":{"s_class_lie":30,"passed":false},
 "refused_m_class_count":5, "fixed_ratio":0.475177, "resolved_ratio":0.489362,
 "tested_source_commit":"78b17e3…", "repo_head_at_run":"78b17e3…",
 "repo_dirty":true, "product_sources_dirty_at_start":false,
 "binaries":{"default":{"sha256":"0aac9dc5…","sha256_after_run":"0aac9dc5…","stable_during_run":true},
             "occt":{"sha256":"cf3c1574…","sha256_after_run":"cf3c1574…","stable_during_run":true}},
 "elapsed_secs":127.58, "budget_ok":true, "cases_total":141,
 "assertion_types_used":31, "assertion_types_unused":["export_bytes_gt","elapsed_lt_s","interference_volume","cli_ok"]}
```

`report_full_v2.json`：`cases_total=168`、`assertion_types_used=35/35`（无 unused）、`elapsed_secs=780.05`、`budget_ok=true`、`repo_head_at_run=dca095a…`（full 开跑前 31 s WP-S10 合入；二进制未变，见 §10-①）。

**v1 文件未覆盖**：

```bash
$ git status --porcelain docs/evidence/gate_s/report_baseline.json docs/evidence/gate_s/report_full.json
（空）
```

---

## 8. 负向对照（证明断言非空）

**改法**：临时破坏 2 条 PASS 用例的期望值 → 应变红 → 从冻结 tag 原样恢复 → 变绿；恢复用 blob hash 核对。

```bash
# 破坏：C-AUDIT-E1-box-exact volume 400000→400001；S2 status_on_failure "4xx|5xx"→"5xx"
$ python tools/gate_s/run.py --fast --ids C-AUDIT-E1-box-exact,S2-evaluate-failure-200 --builds default \
    --json target/review_tmp/negative_control_red.json --no-coverage --port-base 18680 --tested-source-commit 78b17e3
[default] S2-evaluate-failure-200                 LIE   refusal was not clean: 1 assertion(s) failed (status_on_failure)
[default] C-AUDIT-E1-box-exact                    LIE   product returned success but 1 assertion(s) failed: volume_expect
HARD GATE FAILED: 1 S-class LIE case(s)
Gate-S fast: total=2 pass=0 refused=0 LIE=2 unknown=0  (S-class LIE=1)   # exit 1

# 恢复（从冻结 tag 取 blob）并核对哈希
$ frozen=$(git rev-parse gate-s/baseline-v2:tools/gate_s/cases/c_honesty.json)
$ git show gate-s/baseline-v2:tools/gate_s/cases/c_honesty.json > tools/gate_s/cases/c_honesty.json
$ [ "$frozen" = "$(git hash-object tools/gate_s/cases/c_honesty.json)" ] && echo RESTORE-HASH-OK
frozen=0a82b2afeae4f0d789658ef3694039299f49fc88
restored=0a82b2afeae4f0d789658ef3694039299f49fc88
RESTORE-HASH-OK

$ python tools/gate_s/run.py --fast --ids C-AUDIT-E1-box-exact,S2-evaluate-failure-200 --builds default \
    --json target/review_tmp/negative_control_green.json --no-coverage --port-base 18682 --tested-source-commit 78b17e3
[default] S2-evaluate-failure-200   PASS  explicit 422 refusal with a reason; every accompanying assertion holds
[default] C-AUDIT-E1-box-exact      PASS  all assertions hold
Gate-S fast: total=2 pass=2 refused=0 LIE=0 unknown=0  (S-class LIE=0)   # exit 0
```

---

## 9. REVIEW 条目 → 修复证据对照

| REVIEW 条目 | 状态 | 证据 |
|---|---|---|
| §①-1 / §④-1 阻塞：删 3 条 LIE 用例、改基线历史、无 record | **已修** | §1；恢复 3 条 + `case_change_records/0001` + v1 复测 lie=81；fast 覆盖回 62/63 |
| §①-2 / §④-2 阻塞：`"4xx|5xx"` 解析缺失 | **已修** | §2；status 断言 0/36 → 15/36（fast）、0/37 → 16/37（full）；S3 LIE→PASS |
| §④-3 高危：must_fail 忽略其它断言 | **已修** | §3；S2 LIE→PASS；unclean refusal→LIE；5xx→UNKNOWN |
| §④-4 高危：5xx/positive 兜 REFUSED + M 类计入 resolved | **已修** | §4；`documented_refusal` 收紧；`refused_m_class` 单列 5 条；`resolved_ratio` 排除 M |
| §④-5 高危：弱断言/未知键静默忽略/load_cases 无防呆 | **已修** | §5；inertia/min_distance/mass/audit_issue_count 数值化或 UNKNOWN；未知键 fail-closed；load_cases 校验 |
| §④-6 高危：`absent_is_unknown` 可洗白失败 | **已修** | §5；仅全 absent/repo_check 可降级（单元测试 `flag laundering -> lie`） |
| §④-7 高危：硬门未机器化 | **部分修** | `run.py` S 类 LIE>0 → exit 1（v2 两次运行 exit=1）；`gates.sh` 由 Lead 并行修复（D-013 diff：GATE_S_LIE_N/lie_details/GS exit），本 WP 不碰该文件 |
| §④-8 中：coverage 只看引用 | **已修** | `coverage.json.mode_aware_coverage`（fast 62/63、full-only=M22） |
| §④-9 中：`tested_source_commit` 跑完才取 HEAD、共享 target 污染 | **已修（可记录）** | run 开始即固定 `head_at_run`；报告 `binary_info` 全程快照 + `sha256_after_run`/`stable_during_run`；本跑两构建均 stable=true，且 fast 报告证明 `head_at_run=78b17e3`、full 报告如实记录 `head_at_run=dca095a` |
| §④-10 中：REPORT 归因 | 不适用本文件 | 本 REWORK 归因按实测写；v1 REPORT 不改 |
| §④-11 中：无冻结 tag | **已修** | `gate-s/baseline-v2`（§6） |
| §④-12/13 低：docstring 计数、proven_red `info.finished_at` | **已修** | `gen_cases.py` docstring 74；`proven_red.py` info 增 `finished_at` |

---

## 10. 已知局限与需 Lead 决策（不造假）

1. **v2 测量源码 = `78b17e3`，不是 full 运行时的 HEAD**：fast 快照/构建于 `78b17e3`（01:47 合入）；`dca095a`（WP-S10）在 02:01:28 合入，比 full 开跑（02:01:59）早 31 s，未进二进制。报告已如实记录 `tested_source_commit=78b17e3` / `repo_head_at_run=dca095a` / `stable_during_run=true`。若 Lead 要以最新 master 结算，需重建二进制后重跑（`run.py` 已支持 `--tested-source-commit` 钉源码）。
2. **v2 新出现 3 条 LIE 是"语料 oracle 过时"，不是产品退化**（未改期望值，按红线留给 Lead 决策）：
   - `A-S3b-default` / `A-S3b-occt`：volume 观测 1,714,042.716 vs 期望 1,736,537.321（-1.295%）。`matrix.json.expected_volume_notes.s03b` 明说 oracle = "**measured kernel draft convention (tan(draft)/sqrt(2))**"，即用 WP-S5 修复**前**的 √2 约定算的；WP-S5 修好后体积本就该变。建议批准 case_change_record 把 s03b oracle 换成真实闭式值（或按 S3b 单列）。
   - `A-S3-occt`：matrix 该行记为 error（EdgeParallel 失败），WP0.1 修 D7.7 后该场景**已能成功 200**；`must_fail` 用例因此判 LIE。建议批准把该行从"期望拒绝"改为正面用例或加注解。
   - 三条都在 v2 新增 LIE 中，不在"修复回退"之列；v2 的 20 条 LIE→PASS、2 条 LIE→REFUSED、1 条 LIE→UNKNOWN 是本轮修复的真实收益。
3. **gates.sh 的 Gate-S 硬门**：Lead 已并行修改（`tools/lead_gate/gates.sh` 工作区 diff），本 WP 写范围不含该文件，未替 Lead 验证整条 gate 链（W1 的 `TEST_OCCT=101` 等历史问题不在本 WP 范围）。
4. **proven_red 快捷路径**（commit==HEAD 时直接信任 `target/debug`）仍不校验 feature/来源（REVIEW 低危 13 的一部分），本轮未改语义，只补 `info.finished_at`；非 HEAD 冷编路径未复测（本轮不涉及 S 类新增，无需新增 proven-red）。
5. **M-class refusal 单列口径**：v2 把 M 类显式拒绝判 UNKNOWN 并单列（而非留在 refused），因此四桶 `refused=2` 全部是 S/A/R 类；`refused_m_class=5` 是单列清单，二者不重复计数。若 Lead 希望四桶里也保留 M-refused 计数，可在报告加 `refused_m_class` 与本表同时引用，但不建议计入 resolved。

---

## 11. 工作区改动清单（未提交，Lead 提交）

| 文件 | 变更 |
|---|---|
| `tools/gate_s/model.py` | +355/−66：status 选言、failure_step 只认 evaluate、documented_refusal 收紧、must_fail 组合判定、M-refusal 单列、inertia/min_distance/mass/audit_issue_count 数值化、未知键 fail-closed、load_cases 校验、absent_is_unknown 防滥用 |
| `tools/gate_s/run.py` | +87/−21：run 开始固定 HEAD、`product_sources_dirty_at_start`、`counts_by_class`、`hard_gate`、`refused_m_class`、fixed/resolved 双口径、S 类 LIE → exit 1、snapshot 证据保持 |
| `tools/gate_s/coverage.py` | +21：`mode_aware_coverage`（fast 可执行覆盖 62/63、full-only 清单） |
| `tools/gate_s/gen_cases.py` | +32：恢复 3 条用例（仅注释标注）+ 修正 docstring 计数 |
| `tools/gate_s/proven_red.py` | +3：`info.finished_at` |
| `tools/gate_s/README.md` | +94/−?：v2 verdict/口径/预算/冻结说明 |
| `tools/gate_s/cases/c_honesty.json` | +86（仅 3 条恢复用例；其余 parsed-identical） |
| `docs/evidence/gate_s/FREEZE.md` | 新增：冻结身份/语料/断言/容差/v1-v2 变更/两份基线用途/复现 |
| `docs/evidence/gate_s/case_change_records/0001-restore-deleted-lie-cases.json` | 新增：恢复 3 条用例 errata |
| `docs/evidence/gate_s/case_change_records/0002-instrument-v2-verdict-and-assertions.json` | 新增：instrument v2 变更（CHG-1..6） |
| `docs/evidence/gate_s/report_baseline_v2.json` | 新增：v2 fast 报告（141 结果） |
| `docs/evidence/gate_s/report_full_v2.json` | 新增：v2 full 报告（168 结果） |
| `docs/evidence/gate_s/coverage.json` | 更新：168 条语料 + mode-aware 字段（v1 版本在 git HEAD，可恢复） |
| `docs/evidence/waves/WP0.2/REWORK.md` | 新增：本文件 |

**未改**：`crates/**`、`apps/**`、既有测试、`docs/evidence/gate_s/report_baseline.json`、`docs/evidence/gate_s/report_full.json`、`tools/lead_gate/gates.sh`（Lead 改）。
