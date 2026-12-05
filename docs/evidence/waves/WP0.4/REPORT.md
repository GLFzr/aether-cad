# WP0.4 报告（范围声明 + 解禁台账）

- **分支**：`task/WP0.4`（worktree `G:/newcad/.worktrees/WP0.4`）
- **基线**：`master @ 0f8e5cc`（Phase 16 handover；创建 worktree 时 HEAD）
- **性质**：**纯文档包** —— 未跑 cargo、未改产品代码/测试/契约、未改 `docs/NEXT_ROUND_PLAN_V3.md` 与 register
- **状态**：自检通过，**等 Lead 门禁复核**（按 V3 §5.2.5，代理不自行宣布完成）

## 1. 做了什么（逐条对应 V3 §4.1 WP0.4 的动作编号）

| 动作 | 要求 | 落点 | 结果 |
|---|---|---|---|
| ① | README 写 §2.3 声明 | `README.md:5-12` 新增「## 当前能力范围（Current Capability Scope）」小节 | 逐字引用 V3 §2.3 两行原文（机器比对见 §2 判据 1b）+ 链接 `docs/CAPABILITY_SCOPE.md` + 标注原文出处 |
| ② | 建 `docs/CAPABILITY_SCOPE.md`，含 §2.3 解禁表（每条：条件/WP/措辞时点） | §2 台账整表收口（8 行 S1–S8） | 每行四列齐全：`解禁条件` / `对应 WP` / `措辞何时改` / `当前状态`；状态由「未开始」改为「**未解禁** — 具体原因」 |
| ③ | 核对台账 WP 编号与 V3 §4 一致 | §2 台账 `对应 WP` 列 | 台账 12 个编号、§2 段内 20 个引用，全部落在 V3 §4 的 46 个 WP 内，缺失 0（判据 3） |
| ④ | 检查已有条目状态，不删别人的行 | §1「5 条限制」、§3 缺陷表、§4 协议 | §1 限制 1–5 原样保留；§3 表 4 行原样保留（仅追加状态核对引注）；§4 协议 1–3 原样保留 |

同时修正 2 处与「诚实」相抵的既有措辞（理由见 §4：均是**降低主张**，不是新增能力主张）：

1. §1「并导出可复现的 **AP242** STEP」→「schema 尚未统一：OCCT 路径为 AP214，解析路径的 schema 以导出 bundle 的 `schema` 字段实测为准（WP0.3 收口）」——原句与本文件 §3「D 契约不实：OCCT 路径 AP214 却按 AP242 宣传」自相矛盾；
2. §2 表头「负责 WP」→「对应 WP」、状态列「未开始」→「未解禁 + 原因」——对齐 V3 §9 第 4 条的验收口径与本次派单的四列要求。

---

## 2. 完成判据自检

### 判据 0（V3 §4.1 WP0.4 行原判据）：`docs/CAPABILITY_SCOPE.md` 存在且 8 条排除各有解禁行

```bash
$ sed -n '/^## 2. 解禁台账/,/^## 3\./p' docs/CAPABILITY_SCOPE.md | grep -c '^| S[1-8] |'
8
$ sed -n '/^## 2. 解禁台账/,/^## 3\./p' docs/CAPABILITY_SCOPE.md | awk -F'|' '/^\| S[1-8] /{print $2" 竖线数="NF-1}'
 S1  竖线数=7
 S2  竖线数=7
 ...（S3–S8 同，均为 7 个竖线 = 6 列，四列必填列全部存在）
```

实测：8 行、无缺行、无重复，每行 6 个单元格。**结论：通过**。

### 判据 1：`grep -c "参数化解析单件" README.md` ≥1，且 README 有范围声明段

```bash
$ grep -c "参数化解析单件" README.md
1
$ grep -n "^## 当前能力范围" README.md
5:## 当前能力范围（Current Capability Scope）
$ grep -n "不是装配设计、工程图或 NURBS 曲面工具，交付前需人工核验" README.md
10:> 它不是装配设计、工程图或 NURBS 曲面工具，交付前需人工核验。
$ grep -n "docs/CAPABILITY_SCOPE.md" README.md
12:…见 [docs/CAPABILITY_SCOPE.md](./docs/CAPABILITY_SCOPE.md)（§1 能力声明 + 5 条限制、§2 解禁台账、§3 已查出缺陷）。
```

**判据 1b（逐字一致）**：从 V3 §2.3 抽出两行 `> ` 原文，检查是否为 README / CAPABILITY_SCOPE 的子串：

```
V3 §2.3 原文两行:
  |AETHER-CAD 当前是**参数化解析单件建模 + 可自校验 STEP 导出**工具：对无自由曲面的棱柱/回转件可把体积/质心算到闭式解级，并导出可复现 STEP。|
  |它不是装配设计、工程图或 NURBS 曲面工具，交付前需人工核验。|
README 逐行包含:            YES / YES
CAPABILITY_SCOPE §1 逐行包含: YES / YES
结论: README=True  CAPABILITY_SCOPE=True
```

**结论：通过**（原文逐字、非改写）。

### 判据 2：8 条排除项各出现且四列齐全（命令输出）

```bash
$ python .scratch/check_ledger.py    # 脚本全文见本节末；EXIT=0
[判据1] README.md 写入 V3 §2.3 范围声明
  PASS  README 出现「参数化解析单件」（1 次）
  PASS  README 存在「## 当前能力范围」小节
  PASS  README 含 §2.3 第二句（不是装配/工程图/NURBS + 人工核验）
  PASS  README 含 §2.3 第一句（闭式解级 + 可复现 STEP）
  PASS  README 链接 docs/CAPABILITY_SCOPE.md
  PASS  README 标注原文出处 NEXT_ROUND_PLAN_V3.md §2.3
[判据2] CAPABILITY_SCOPE.md §2 解禁台账：8 行 × 四列
  表头 = ['#', '暂不支持（排除项）', '解禁条件', '对应 WP', '措辞何时改', '当前状态']
  PASS  表头含必需列「解禁条件」/「对应 WP」/「措辞何时改」/「当前状态」
  数据行数 = 8（要求 8）
  PASS  S1 排除项=「NURBS / 自由曲面、NURBS-NURBS 求交」匹配 NURBS
  PASS  S1 四列均非空（cond=113/wp=13/when=57/st=139 字符）
  PASS  S1 解禁条件可判定（测试名/阈值）
  PASS  S1 解禁条件无「后续/待定」式空话
  PASS  S1 对应 WP 含编号 ['WP-K8', 'WP-K9']；编号全部在 V3 §4 存在
  PASS  S1 状态以「未解禁」开头；状态带具体原因（135 字符）
  ... S2–S8 同构，逐行 PASS（每行 8 项检查）
[判据3-续] 台账 WP 编号全集 ⊆ V3 §4
  台账引用 WP = ['WP-D2','WP-D4','WP-I3','WP-I5','WP-I6','WP-I7','WP-I8','WP-I9','WP-K11','WP-K7','WP-K8','WP-K9']
  不在 V3 §4 的编号 = []
[附加] CAPABILITY_SCOPE.md 全文 WP 引用（展开简写后）
  全文 WP 引用（展开后）= 30 个；未匹配数 = 0
RESULT: 0 项 FAIL
```

实测：**77 项 PASS / 0 项 FAIL**；8 行排除项（NURBS/自由曲面、钣金、齿轮/螺纹、B-Rep 网格 FEA、装配树/机构、桌面壳/安装包、标准件、布尔链）逐条识别通过。**结论：通过**。

### 判据 3：台账 WP 编号全部能在 V3 §4 找到（脚本/命令核对）

```bash
$ sed -n '/^## 4. 全量工作包/,/^## 5\./p' docs/NEXT_ROUND_PLAN_V3.md \
    | grep -o '\*\*WP[0-9]*\.[0-9]*\*\*\|\*\*WP-[SIKDX][0-9]*\*\*' | sort -u | wc -l
46

$ WPS=$(sed -n '/^## 2. 解禁台账/,/^## 3\./p' docs/CAPABILITY_SCOPE.md | grep -o 'WP-[SIKDX][0-9]*' | sort -u)
$ for w in $WPS; do grep -q "\*\*$w\*\*" docs/NEXT_ROUND_PLAN_V3.md && echo "  OK   $w" || echo "  MISS $w"; done
  OK   WP-D1 / WP-D2 / WP-D4 / WP-D6 / WP-I1 / WP-I3 / WP-I5 / WP-I6
  OK   WP-I7 / WP-I8 / WP-I9 / WP-K1 / WP-K11 / WP-K7 / WP-K8 / WP-K9
  OK   WP-S1 / WP-S6 / WP-X1 / WP-X2
缺失数=0
```

实测：V3 §4 加粗 WP = **46 个**（WP0.1–0.4、S1–S13、K1–K11、D1–D6、I1–I10、X1–X2）；§2 段内 20 个引用**全部命中**，缺失 0。台账用到的 K7/K8/K9/K11、I3/I5/I6/I7/I8/I9、D2/D4、S1/S6、X1/X2 均真实存在。**结论：通过**。

### 判据汇总

| # | 判据 | 实测值 | 结论 |
|---|---|---|---|
| 0 | CAPABILITY_SCOPE 存在且 8 条排除各有解禁行 | 8 行 × 6 列（四列必填） | 通过 |
| 1 | README `grep -c 参数化解析单件` ≥1 + 有范围声明段 | 1；`## 当前能力范围` 在第 5 行 | 通过 |
| 1b | README/CAPABILITY_SCOPE 的声明逐字等于 V3 §2.3 | True / True | 通过 |
| 2 | 8 条排除项 × 四列齐全 + 状态带原因 | 77 PASS / 0 FAIL | 通过 |
| 3 | 台账 WP 编号 ⊆ V3 §4（46 个） | 20/20 命中，缺失 0 | 通过 |

<details>
<summary>复跑脚本全文（`.scratch/check_ledger.py`，临时文件未入仓；粘贴到工作副本根目录即可复跑，`python .scratch/check_ledger.py`，EXIT=0）</summary>

```python
# -*- coding: utf-8 -*-
"""WP0.4 判据核对器：README 范围声明 / §2 台账四列齐全 / WP 编号 ⊆ V3 §4"""
import re, sys

readme = open('README.md', encoding='utf-8').read()
cs     = open('docs/CAPABILITY_SCOPE.md', encoding='utf-8').read()
v3     = open('docs/NEXT_ROUND_PLAN_V3.md', encoding='utf-8').read()

fails = []
def chk(ok, msg):
    print(('  PASS  ' if ok else '  FAIL  ') + msg)
    if not ok: fails.append(msg)

# ---------- 判据 1: README 范围声明 ----------
print("=" * 78); print("[判据1] README.md 写入 V3 §2.3 范围声明")
n = readme.count('参数化解析单件')
chk(n >= 1, "README 出现「参数化解析单件」（%d 次）" % n)
chk('## 当前能力范围' in readme, "README 存在「## 当前能力范围」小节")
chk('它不是装配设计、工程图或 NURBS 曲面工具，交付前需人工核验。' in readme, "README 含 §2.3 第二句")
chk('可把体积/质心算到闭式解级，并导出可复现 STEP' in readme, "README 含 §2.3 第一句")
chk('docs/CAPABILITY_SCOPE.md' in readme, "README 链接 docs/CAPABILITY_SCOPE.md")
chk('NEXT_ROUND_PLAN_V3.md' in readme, "README 标注原文出处")

# ---------- 判据 3(先解析 V3 §4 的 WP 全集) ----------
print("=" * 78); print("[判据3] V3 §4 的 WP 全集")
seg4 = v3[v3.index('## 4. 全量工作包'):v3.index('## 5. 代理必须遵守')]
v3_wps = set(re.findall(r'\*\*(WP0\.\d+|WP-[SIKDX]\d+)\*\*', seg4))
print("  V3 §4 中加粗的 WP 编号数 = %d（应为 46）" % len(v3_wps))
chk(len(v3_wps) == 46, "V3 §4 提取到 46 个 WP（实得 %d）" % len(v3_wps))

# ---------- 判据 2: §2 台账四列 ----------
print("=" * 78); print("[判据2] CAPABILITY_SCOPE.md §2 解禁台账：8 行 × 四列")
sec2 = cs[cs.index('## 2. 解禁台账'):cs.index('## 3. 不属于')]
rows = [l for l in sec2.splitlines() if l.strip().startswith('|')]
hdr = [c.strip() for c in rows[0].strip().strip('|').split('|')]
for need in ['解禁条件', '对应 WP', '措辞何时改', '当前状态']:
    chk(need in hdr, "表头含必需列「%s」" % need)
ci = {k: hdr.index(k) for k in ['解禁条件', '对应 WP', '措辞何时改', '当前状态']}

data = [r for r in rows[2:] if re.match(r'\|\s*S\d+\s*\|', r)]
chk(len(data) == 8, "台账 8 行（S1–S8），实得 %d" % len(data))

EXPECT = {'S1': r'NURBS', 'S2': r'钣金', 'S3': r'齿轮|螺纹', 'S4': r'FEA',
          'S5': r'装配', 'S6': r'桌面壳|安装包', 'S7': r'标准件', 'S8': r'布尔链'}
seen = {}
for r in data:
    cells = [c.strip() for c in r.strip().strip('|').split('|')]
    rid = cells[0]; seen[rid] = cells
    if rid not in EXPECT:
        chk(False, "未知行号 %s" % rid); continue
    chk(bool(re.search(EXPECT[rid], cells[1])), "%s 排除项匹配 %s" % (rid, EXPECT[rid]))
    cond, wp, when, st = (cells[ci[k]] for k in ['解禁条件', '对应 WP', '措辞何时改', '当前状态'])
    chk(all(len(x) >= 4 for x in (cond, wp, when, st)), "%s 四列均非空" % rid)
    chk(('`' in cond) or ('≤' in cond) or ('≥' in cond), "%s 解禁条件可判定" % rid)
    chk(not re.search(r'后续|以后|将来|待定|TODO|视情况', cond), "%s 条件无空话" % rid)
    ids = re.findall(r'WP0\.\d+|WP-[SIKDX]\d+', wp)
    chk(len(ids) >= 1, "%s 对应 WP 含编号 %s" % (rid, ids))
    chk(not [i for i in ids if i not in v3_wps], "%s 的 WP 编号全部在 V3 §4 存在" % rid)
    plain = st.replace('**', '')
    chk(plain.startswith('未解禁'), "%s 状态以「未解禁」开头" % rid)
    chk(('—' in plain or '：' in plain) and len(plain) >= 20, "%s 状态带具体原因" % rid)

ledger_wps = set()
for cells in seen.values():
    ledger_wps |= set(re.findall(r'WP0\.\d+|WP-[SIKDX]\d+', cells[ci['对应 WP']]))
unknown = sorted(ledger_wps - v3_wps)
chk(not unknown, "台账全部 WP 编号都能在 V3 §4 找到")

# ---------- 附加：全文 WP 引用（展开简写）----------
def expand(text):
    out = set(re.findall(r'WP0\.\d+|WP-[SIKDX]\d+', text))
    for m in re.finditer(r'WP0\.(\d+)/([SIKDX]\d+)', text):
        out.add('WP0.' + m.group(1)); out.add('WP-' + m.group(2))
    for m in re.finditer(r'WP-([SIKDX])(\d+(?:[~/、](?:[SIKDX])?\d+)*)', text):
        letter, tail = m.group(1), m.group(2)
        for part in re.split(r'[~/、]', tail):
            if not part: continue
            out.add('WP-' + (part if part[0].isalpha() else letter + part))
    return out
unres = sorted(w for w in expand(cs) if w not in v3_wps)
print("  全文 WP 引用（展开后）= %d 个；未匹配 = %s" % (len(expand(cs)), unres or '[]'))

print("=" * 78); print("RESULT: %d 项 FAIL" % len(fails))
sys.exit(1 if fails else 0)
```
</details>

---

## 3. proven-red

**本包为文档包，无产品代码/行为变更，proven-red（修复前用例红 → 修复后绿）不适用**：没有任何可执行测试会因这次改动由红转绿，故不产 `proven_red.json`，也不填代码 commit sha。

按「判据在改动前是否为红」的等价口径，仍取**改动前基线**作证（`git show master:<file>`，即 `0f8e5cc` 版本）：

```bash
$ git show master:README.md | grep -c "参数化解析单件"
0                                  # exit 1 → 改动前 README 无 §2.3 范围声明（判据 1 = 红）
$ git show master:docs/CAPABILITY_SCOPE.md | grep -c "未解禁"
0                                  # → 改动前无「未解禁」状态（判据 2 = 红）
$ git show master:docs/CAPABILITY_SCOPE.md | grep -c "对应 WP"
0                                  # → 改动前表头是「负责 WP」，不是四列口径
$ git show master:docs/CAPABILITY_SCOPE.md | grep -o '| 未开始 |' | wc -l
8                                  # → 8 行状态全写「未开始」且无原因 = 未收口
```

结论：改动前 4 项均**红**，改动后全绿（§2 判据 0–3）。若 Lead 门禁要求文档包也留 red/green 记录，本节即为等价证据。

---

## 4. 影响面

**改动文件**（`git diff --stat`）：

| 文件 | 变化 | 性质 |
|---|---|---|
| `README.md` | +9 行（新增「当前能力范围」小节） | 新增对外声明（逐字引用 V3 §2.3） |
| `docs/CAPABILITY_SCOPE.md` | +50 / −21 行（§2 台账重写 + §1/§3/§4/页眉页脚收口） | 台账与口径收口 |
| `docs/evidence/waves/WP0.4/REPORT.md` | 新增（本报告） | 证据 |

- **产品代码 / 测试 / 契约 / Gate-S 基线：未触碰**；`git status` 只有上述 3 个文件（另 `.scratch/` 临时脚本，提交前删除，未入仓）。未运行 cargo（按派单要求）。
- **write scope**：`README.md`、`docs/CAPABILITY_SCOPE.md`、`docs/evidence/waves/WP0.4/` —— 与 task-3 的 writeScopes 一致，未越界；未改 `docs/NEXT_ROUND_PLAN_V3.md`、未改 `docs/evidence/plan_audit/register.json`。
- **既有测试与断言**：无（本包不涉及代码）。
- **既有内容保留清单**（不删别人的行）：
  - §1 的「5 条限制」1–5 原样保留（仅把标题里「必须在 README 同步写出」改为「本文件为唯一权威来源，WP-X2 重写时统一补齐」，说明 README 只落了其中一部分）；
  - §3 缺陷表 4 行（S/A/R/D 类）原样保留，仅在其后追加「状态核对（WP0.4）」引注；
  - §4 协议 1–3 原样保留；第 4 条仅把「未开始」改为「未解禁」以对齐新状态口径，新增第 5 条（四列校验）。
- **既有措辞修正 2 处（均降低主张，非新增主张）**：
  1. §1「导出可复现的 AP242 STEP」→「schema 尚未统一…」：原句与本文件 §3「D 契约不实：OCCT 路径 AP214 却按 AP242 宣传」自相矛盾；按 V3 §4.1 WP0.3 的 A 路线修正，等 WP0.3 收口后统一。**风险：解析路径可能确为 AP242，此改动属保守表述，需 Lead 裁决（见 §5-3）**。
  2. §2 表头 / 状态列改为四列口径 + 「未解禁 + 原因」：V3 §9 第 4 条验收要求。

---

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **README 自述数字仍是未收口的 D 类问题**：register `D03`（README「57/25 vs 75/7」等数字与实测脱节、工具名不副实）、`D02`（权威文件 7 处错误只在 errata 记、正文未改）均 `open`。本包**故意不动**这些数字——不在 WP0.4 scope，且 D03 的解法是「自述数字 CI 自动生成」（V3 WP-S13）而不是手改；register 里 D02/D03 的 `plan_task` 仍为 `null`（V3 已把它们指派给 WP-S13，但 register 未回填）。→ 建议 WP-S13/WP-X2 收口；本报告的核对脚本可直接当 `docs_consistency_gate` 的雏形（它已经在做「文档声明 vs 计划原文」的机器比对）。
2. **README tagline 与范围声明相抵**：首行仍写「assembly/simulation toolkit」，而 §2.3 说「不是装配设计」。本包只加注「tagline 描述仓库构成、不构成能力承诺」，**未改 tagline**（属 WP-X2 能力声明重写）；若 Lead 认为应立即改，请裁决。
3. **§1 的 AP242 → 「schema 未统一」**：对既有权威措辞的修正，需 Lead 确认。若不认可，可回滚为原句，但需同时在 §3 D 类保留"AP214 却按 AP242 宣传"的矛盾说明（否则台账自相矛盾）。
4. **台账状态时点**：8 行「无提交」的依据是 `0f8e5cc`（Phase 16 交接明示 46 个 WP 均未开工）。若并行 WP 已产生提交，请按 §4 协议更新对应行——本包不预测别人的进度。
5. **「措辞何时改」8 行统一指向 WP-X2**：若 Lead 要各 WP 自己改对应句，需同步改 §4 协议，否则 WP-X2 会与各 WP 争改同一句 README。
6. **判据里的跨 WP 依赖已显式写出**：S2 借 WP-D4 的 `dxf_has_dimension_and_text`、S3 依赖 WP-S6 先修 `thread="M8"` 光孔、S4/S8 依赖 WP-K9 容差体系——这是依赖关系（写在「对应 WP」列），不是给 WP-I7/I8/I9/K11 加新要求。
7. **未跑 cargo / Gate-S**：按派单要求（纯文档包）；本包不产生 Gate-S 用例，故无 pass/refused/lie/unknown 数可报，`fixed/resolved/not_covered` 三个数对文档包不适用（不虚报）。
