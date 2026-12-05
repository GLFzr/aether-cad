# Gate-S：把"解决 90%"从口号变成一次测量

> 制定：Lead · 2026-12-05 · 状态：**规格（待随 `NEXT_ROUND_PLAN_V2.md` 落地）**
> 目的：下一轮的"问题消解率 ≥90%"与"工业水平 ≥85%"必须是**跑出来的数**，不是文档里的叙述。
> 前提：三套独立证据包**本身都可复跑**——`docs/evidence/deep_test/`（74 模型 + 66 行矩阵 + 两个保留二进制）、
> `docs/challenge_exam/`（14 模型 + `aether_http.py` + steps 脚本）、`docs/evidence/independent_audit/`（E 探针描述）。
> 本规格把它们固化成一台仪器，动工前冻结、收工时跑一次出分。

---

## 1. 三个语料（动工前冻结，打 tag `gate-s/baseline`）

| 语料 | 内容 | 用途 | 来源 |
|---|---|---|---|
| **Corpus-A 广度** | 74 个 `.aether` + `matrix.json` 66 行（含 `expected_volume`、`build`、`step` 摘要） | 覆盖面：16 类工业场景不退化 | `docs/evidence/deep_test/models/` + `matrix.json` |
| **Corpus-B 交付** | HTC180 三件 + 7 个 probe 模型 + `steps_housing.json` / `run_parts.json` / `run_asm.json` | 交付链：10 个维度能不能"发模/发客户" | `docs/challenge_exam/models/` + `tools/` |
| **Corpus-C 诚实** | 24 条静默错误 + LEAD_PROBES 5 条 + 审计可脚本化负向探针 | 信任：不许返回成功却给错东西 | `deep_test` §17 / `LEAD_PROBES.md` / `CAPABILITY_AUDIT.md` §3 |

**不新建模型库**：现有语料已覆盖 16 类场景与真实考题，新造模型只会引入"自己出题自己答"的偏差。缺的用例用参数化变体补（同模型改 `@param`）。

---

## 2. 用例 schema（一条 = 一个断言组）

```json
{
  "id": "A-M10",
  "corpus": "A",
  "kind": "eval | export | roundtrip | mcp | cli",
  "model": "p10_multi_let.aether",
  "build": "both | default | occt",
  "steps": ["evaluate", "export:stp", "reparse"],
  "expect": {
    "http": 200,
    "error_empty": true,
    "volume_rel_tol": 1e-6,
    "volume_expect": 12345.678,
    "bbox_tol_mm": 1e-6,
    "representation": "MANIFOLD_SOLID_BREP",
    "schema": "AP242",
    "export_bytes_gt": 0,
    "roundtrip_rel_tol": 1e-6,
    "shell_count_equals_solids": true,
    "no_stale_state": true,
    "status_on_failure": "4xx|5xx",
    "elapsed_lt_s": 15
  },
  "class": "S | A | M | R | D",
  "register_ids": ["K0xx"],
  "proven_red": {"commit": "<sha>", "observed": "HTTP 200 + FACETED_BREP 229297B", "date": "..."}
}
```

**只有 12 种原子断言**（上表列出的这些）。写不出原子断言的需求，不许进 Gate-S——它本来就是用来拒绝"看起来对"的。

判定：
- 全部断言成立 → **PASS**
- 断言要求"失败"且系统给出**非 2xx/`error` 非空/MCP `status:"unsupported"`** → **REFUSED**（诚实但不会）
- 期望失败/正确，系统却返回成功且值错 → **LIE**
- 超时、崩溃、无法判定 → **UNKNOWN**（按不通过计，fail-closed）

---

## 3. 四个数，不是两个

```
pass      = 行为正确（对独立 oracle：闭式解 / 蒙特卡洛 / 第二套 parser / STL 积分）
refused   = 显式拒绝且带原因
lie       = 返回成功但错        ← 一票否决
unknown   = 超时/崩溃/不可判定
```

- `fixed_ratio  = pass / total` —— **真修好的比例**（对应"能力"）
- `resolved_ratio = (pass + refused) / total` —— **问题消解比例**（对应"90%"）
- **硬门**：`lie == 0`（在 S 类用例上）。任何 S 类 LIE 存在 → 本轮判定**不通过**，与比例无关。

这条拆分的意义：把"修好了"和"改成诚实拒绝"分开报，**不许混成一个数**对外说 90%。

---

## 4. 防作弊（比断言更重要）

1. **冻结**：语料 + 断言 + 容差在动工前 `git tag gate-s/baseline`。之后任何用例改动必须写 `case_change_record`（原断言 / 新断言 / 依据 / 谁批），进入 errata 台账。
2. **proven-red**：每条 S 类用例必须先在**修复前的 commit** 上跑一次并保存 exit code + 输出摘要。没有 proven-red 的"修复"不计分。
3. **只走产品入口**：runner 只用 HTTP / MCP / CLI。禁止直接调内核 API——否则抓不到接口层的谎（而这轮 90% 的核心恰恰是接口层）。
4. **可追溯**：每次跑记录 `git HEAD` + 二进制 `sha256` + OCCT 版本 + 运行时长。
5. **容差在 baseline 里**：不许为了让用例变绿而放宽容差；要改就写 record。
6. **两构建都跑**：`default` 与 `--features occt` 各跑一遍。任何一个构建出 LIE 都算 LIE。

---

## 5. 两层执行

| 层 | 内容 | 预算 | 何时跑 |
|---|---|---|---|
| `fast` | 全部模型求值 + 体积/bbox/表示/状态码/耗时 | ≤ 6 min | 每次合并前（CI 默认） |
| `full` | + 全部导出、STEP 回读、MCP 工具面、CLI 82 件、两构建对照 | ≤ 40 min | 每波结束、收工 |

实现：复用 `docs/evidence/deep_test/tools/dt.py`（HTTP 驱动 + 模型 runner）与 `docs/challenge_exam/tools/aether_http.py`，扩成 `tools/gate_s/`；结果写 `docs/evidence/gate_s/report_<date>.json` + 人读表。

---

## 6. 与两个目标的关系（这是它存在的理由）

- **M1 问题消解率（≥90%）**：分母 = `register.json` 冻结条目；**每条必须挂 ≥1 个 Gate-S 用例**，没有用例的条目**不算已解决**（防止"文档说修了"）。
- **M2 工业水平（≥85%）**：分母 = 工业审计员要求清单的加权条目；Corpus-B（考题 10 维）是其中最大的可测子集——每个维度必须有 Gate-S 断言，不许用"部分通过"含糊计分。
- 收工判定：`report_<date>.json` 的两个比值 + `lie==0` + proven-red 台账齐全。

---

## 7. 这台仪器现在就能建（约 1.5 人日）

| 步 | 内容 | 产出 |
|---|---|---|
| S1 | 从 `matrix.json` 66 行自动生成 Corpus-A 用例（断言 = 期望体积 rel_tol + 表示 + 状态码） | `cases/a_*.json` |
| S2 | 从 `steps_housing.json` 等生成 Corpus-B 用例（10 维 → ≥24 条断言） | `cases/b_*.json` |
| S3 | 手写 Corpus-C（24 + 5 + 审计探针，约 35 条） | `cases/c_*.json` |
| S4 | runner + 报告 + proven-red 记录器 | `tools/gate_s/run.py` |
| S5 | 在 HEAD `e601ff1` 上跑一次 baseline，把 LIE 数钉死（预期 20+） | `report_baseline.json` |

**S5 的产物是本轮最重要的基线数字**：它把"现在到底有多少条谎"从估计变成事实，也是下一轮唯一有意义的对照。
