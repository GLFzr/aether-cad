#!/usr/bin/env python
"""WP-X1 report generator: report JSON -> docs/evidence/waves/WP-X1/REPORT.md + SUMMARY.md."""
import json
import os
import sys
import time

REPO = r"G:/newcad"
sys.path.insert(0, os.path.join(REPO, "tools", "gate_s"))
import model  # noqa: E402

WP_MAP = {
    "S01": "WP-S4", "S02": "WP-S7", "S03": "WP-S12", "S05": "WP-S2", "S06": "WP-S2",
    "S07": "WP-S2", "S08": "WP-S1", "S09": "WP-S4", "S10": "WP-S2", "S11": "WP-S11",
    "S12": "WP-S9", "S13": "WP-S9", "S14": "WP-S2", "S15": "WP-S7", "S16": "WP-S2",
    "A01": "WP-S4", "A02": "WP-S3", "A03": "WP-S4", "A06": "WP-S8", "A07": "WP-S8",
    "A08": "WP-S8", "A10": "WP-K1", "A11": "WP-D4",
    "M02": "WP-S11", "M06": "WP-D4", "M08": "WP-I1", "M09": "WP-I2", "M17": "WP-K5",
    "M18": "WP-K5", "M20": "WP-K11", "M24": "WP-S3",
    "R02": "WP-K3", "R03": "WP-K3", "R04": "WP-K3",
    "D01": "WP-S12", "D02": "WP-S13", "D03": "WP-S13", "D04": "WP-S12",
}


def load(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def wp_of(rid):
    return WP_MAP.get(rid, "（V3 无直接 WP / register open）")


def main():
    report_path = sys.argv[1]
    label = sys.argv[2] if len(sys.argv) > 2 else "PRELIM"
    out_dir = os.path.join(REPO, "docs", "evidence", "waves", "WP-X1")
    report = load(report_path)
    cases = {}
    for name in sorted(os.listdir(os.path.join(REPO, "tools", "gate_s", "cases"))):
        if not name.endswith(".json"):
            continue
        for case in load(os.path.join(REPO, "tools", "gate_s", "cases", name)):
            cases[case["id"]] = case
    reg = {row["id"]: row for row in load(os.path.join(REPO, "docs", "evidence", "plan_audit", "register.json"))}
    try:
        nc = load(os.path.join(REPO, "docs", "evidence", "gate_s", "negative_controls.json"))
    except OSError:
        nc = {}
    results = report["results"]
    by_build = report["counts_by_build"]
    default = by_build.get("default", {})
    occt = by_build.get("occt", {})
    product = {"total": default.get("total", 0) + occt.get("total", 0),
               "pass": default.get("pass", 0) + occt.get("pass", 0),
               "refused": default.get("refused", 0) + occt.get("refused", 0),
               "lie": default.get("lie", 0) + occt.get("lie", 0),
               "unknown": default.get("unknown", 0) + occt.get("unknown", 0)}
    analytic = by_build.get("analytic", {})
    prod_lies = [r for r in results if r["verdict"] == "lie" and model.build_family(r["build"]) == "default"]
    prod_lies_s = [r for r in prod_lies if r["class"] == "S"]
    ana_lies = [r for r in results if r["verdict"] == "lie" and model.build_family(r["build"]) == "analytic"]
    ana_lies_s = [r for r in ana_lies if r["class"] == "S"]
    # cross-build verdict deltas
    idx = {}
    for r in results:
        idx.setdefault(r["id"], {})[model.build_family(r["build"])] = r
    deltas = []
    for cid, builds in sorted(idx.items()):
        a = builds.get("analytic")
        d = builds.get("default")
        if a and d and a["verdict"] != d["verdict"]:
            deltas.append((cid, a, d))
    cov = report.get("register_coverage") or {}
    per_build_cov = cov.get("per_build") or {}
    total = report["cases_total"]
    counts = report["counts"]
    lines = []
    w = lines.append
    w("# WP-X1 Gate-S 全量报告（%s）" % label)
    w("")
    w("> 生成：impl-x1 · %s · 分支 `task/WP-X1` · 本文件由 `report JSON` 自动生成后人工校订。" % time.strftime("%Y-%m-%d %H:%M"))
    w("> 判据：V3 §4.6 WP-X1（`lie_count==0`（S 类）、`resolved_ratio` 写入报告、负向对照条目数 ≥ 覆盖条数）。")
    w("> 硬门口径：**D-034 = 产品默认构建（shipped build）的 S 类 LIE 必须为 0**；解析构建残余只披露，不声称清零。")
    w("")
    if label != "FINAL":
        w("> **状态：PRELIM（预跑）**。最终 `report_final.json` 须在 Lead 的“master 冻结”安静窗口内、"
          "两构建 canonical 路径重建后重跑；本文件的所有数字届时以最终 full 为准。")
        w("")
    w("## 0. 一页摘要")
    w("")
    w("| 指标 | 产品默认构建（= OCCT，硬门依据） | 解析构建（library mode） |")
    w("|---|---|---|")
    w("| results | %d | %d |" % (product["total"], analytic.get("total", 0)))
    w("| pass / refused / LIE / unknown | %d / %d / **%d** / %d | %d / %d / %d / %d |"
      % (product["pass"], product["refused"], product["lie"], product["unknown"],
         analytic.get("pass", 0), analytic.get("refused", 0), analytic.get("lie", 0), analytic.get("unknown", 0)))
    w("| **S 类 LIE（硬门）** | **%d** | %d（D-034 披露项） |" % (len(prod_lies_s), len(ana_lies_s)))
    w("| register 执行覆盖（open 63） | %d/63 | %d/63 |"
      % (per_build_cov.get("default", {}).get("covered_open", 0),
         per_build_cov.get("analytic", {}).get("covered_open", 0)))
    w("")
    w("| 全语料 ratios | 值 | 定义 |")
    w("|---|---|---|")
    w("| total results | %d | 两构建 + occt 别名（181 条用例展开） |" % total)
    w("| counts | pass %d / refused %d / LIE %d / unknown %d | GATE_S_SPEC §3 四桶 |"
      % (counts.get("pass", 0), counts.get("refused", 0), counts.get("lie", 0), counts.get("unknown", 0)))
    w("| fixed_ratio | %s | pass/total |" % report.get("fixed_ratio"))
    w("| fixed_ratio_strict | %s | (pass - required_rejection)/total（D-018） |" % report.get("fixed_ratio_strict"))
    w("| **resolved_ratio** | **%s** | (pass + refused_non_M)/total（V3 §5.2-4） |" % report.get("resolved_ratio"))
    w("| required-rejection PASS | %d | must_fail 用例被干净拒绝（D-018） |" % report.get("pass_required_rejection_count", 0))
    w("| M 类能力拒绝（不计 resolved） | %d | `refused_m_class` |" % report.get("refused_m_class_count", 0))
    w("| 负向对照台账 | %d 条 / %d 个 register | 要求条数 ≥ 覆盖条数（63） |"
      % ((nc.get("counts") or {}).get("controls_total", 0), (nc.get("counts") or {}).get("registers_with_control", 0)))
    w("")
    w("**硬门结论（按 D-034）**：产品默认构建 **S 类 LIE = %d** → **%s**。"
      % (len(prod_lies_s), "**PASS**" if len(prod_lies_s) == 0 else "**FAIL（未通过）**"))
    if label != "FINAL":
        w("（PRELIM：产品默认 S-lie 仍为 %d，WP-SLIE 修复合并后重跑；解析残余 %d 条逐条列于 §4.3。）"
          % (len(prod_lies_s), len(ana_lies_s)))
    w("")
    w("## 1. 目标与范围")
    w("")
    w("**目标**：按要求 D-039 修掉 Gate-S v3 的产品默认构建覆盖缺口，跑 `--full` 两构建，产出 `report_final.json` + "
      "负向对照台账 + 五段报告，并如实报数（fixed / resolved / not_covered 三段）。")
    w("")
    w("| 项 | 内容 |")
    w("|---|---|")
    w("| 缺口的量化（D-039） | v3 报告：123 条产品能力用例映射到 `analytic`，产品默认构建只有 6 个执行结果、覆盖 **7/63** open register；"
      "D-034 的“产品默认 0 S-lie”是这一覆盖假象的产物 |")
    w("| 本包范围 | `tools/gate_s/**` 仪器增强（`also_builds` 等）、语料 triage/修正（逐条 case_change_record）、"
      "负向对照台账、两构建 full 报告；**不改产品代码/产品测试** |")
    w("| 不在范围 | 修复产品缺陷（由 Lead 派 WP-SLIE 等）；X2 的能力声明重写；新增其他 WP 草案用例（D-045 未授权项） |")
    w("| 判据 | `lie_count==0`（S 类，产品默认构建）；`resolved_ratio` 写入报告；台账条目数 ≥ 覆盖条数 |")
    w("")
    w("## 2. 实现要点")
    w("")
    w("### 2.1 仪器改动（全部向后兼容）")
    w("")
    w("| # | 改动 | 文件 | 验证 |")
    w("|---|---|---|---|")
    w("| 1 | case schema 新增可选 `also_builds`；`case_builds()` 展开 + build-family 去重（`occt`==`default`）；"
      "`load_cases` 对未知/冗余标签 fail-closed | `tools/gate_s/model.py` | `selftest_select.py` 覆盖 22 项断言 |")
    w("| 2 | `select_cases` 改用 `model.case_builds`（无 `also_builds` 时与 v3 输出逐条一致）；新增 `--cases-dir` | `tools/gate_s/run.py` | selftest 的 v3 兼容用例 |")
    w("| 3 | 报告 schema v4：`case_corpus_sha`、`register_coverage`（逐构建执行口径）、`s_lie_count_by_build(_family)`、"
      "`s_lie_count_product_default`/`s_lie_count_analytic`、`hard_gate.basis`（D-034） | `tools/gate_s/run.py` | 本报告 §3 |")
    w("| 4 | `coverage.py`：`per_build_static_coverage` + `register_coverage_from_results()` | `tools/gate_s/coverage.py` | `coverage.json` |")
    w("| 5 | `proven_red.py --binary BUILD=PATH`（用 preserved 0f8e5cc 二进制现跑，不必冷构建 worktree） | `tools/gate_s/proven_red.py` | 负向对照 raw JSON |")
    w("| 6 | `check_degraded` 支持 `{'snapshot':'last','expect':bool}`（旧全文档扫描在多特征流水线读 snapshot 0 恒 LIE；布尔形式行为不变） | `tools/gate_s/model.py` | S16 用例 + 既有语料复跑 |")
    w("| 7 | 自测 `selftest_select.py` + README 更新 | `tools/gate_s/` | `python tools/gate_s/selftest_select.py` = ALL OK |")
    w("")
    w("### 2.2 语料 triage 摘要（详见 `docs/evidence/waves/WP-X1/coverage_triage.md`）")
    w("")
    w("| 项 | 数量 | 说明 |")
    w("|---|---|---|")
    w("| `also_builds:[\"default\"]` 新增 | 117 | analytic 产品能力用例（evaluate/export/measure/CLI/MCP 序列）；4 条 `kind:\"repo\"` 台账用例不加 |")
    w("| 产品默认 register 覆盖 | **7/63 → 60/63** | 缺 D02/D03/M23：只被 repo 用例引用，按构造无产品构建可观测证据（披露，不用 repo 用例充数） |")
    w("| product-defect（两构建同判的既有缺陷） | 19 | 逐条见 §4.2；全部映射 open register |")
    w("| product-defect（仅 shipped 路径新暴露） | 1 | `C-SILENT-tiny_dim`（解析构建已拒绝、产品默认仍 200）→ WP-SLIE |")
    w("| build-semantics（解析折面近似 lie / 产品默认真 B-Rep pass） | 4 | A-S6、A-S6b、B-C-fillet、C-LEAD-1：解析侧残余，D-034 披露项 |")
    w("| build-semantics（S16 截断语义） | 1 | 产品默认不截断（EXACT/16 凸边），解析构建才 truncate(12) 且须标 degraded |")
    w("| case-bug 修正 | 2 | `C-AUDIT-M12-surface`（WP-K7 已实现 sphere，旧 must_fail 过时）；`C-AUDIT-S16-*` 断言读错快照（仪器修复 + 用例拆分） |")
    w("| 负向对照加强 | 3 | M22（CLI 输出结构）、R04（max_growth 收紧）、D02（契约正文标记） |")
    w("| 删除用例 | 0 | — |")
    w("")
    w("## 3. 证据")
    w("")
    w("### 3.1 命令与环境")
    w("")
    w("```bash")
    w("export TMP='G:\\newcad\\target\\tmp'; export TEMP=\"$TMP\"")
    w("export OCCT_ROOT='G:\\newcad\\target\\occt-prebuilt\\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'")
    w("export CARGO_TARGET_DIR=G:/newcad/target")
    w("cargo build -j 1 -p aether-app")
    w("CARGO_TARGET_DIR=G:/newcad/target/analytic cargo build -j 1 -p aether-app --no-default-features")
    w("python tools/gate_s/selftest_select.py")
    w("python tools/gate_s/run.py --full --builds analytic,default \\")
    w("    --cases-dir tools/gate_s/cases --json <report path>")
    w("```")
    w("")
    w("报告：`%s`；mode=`%s`；耗时 %.1f s / 预算 %d s（budget_ok=%s）；repo_head_at_run=`%s`；"
      "tested_source_commit=`%s`（basis: %s）；product_sources_dirty_at_start=%s。"
      % (report_path.replace(REPO + "/", ""), report.get("mode"), report.get("elapsed_secs", 0),
         report.get("budget_secs", 0), report.get("budget_ok"),
         report.get("repo_head_at_run"), report.get("tested_source_commit"),
         report.get("tested_source_commit_basis"), report.get("product_sources_dirty_at_start")))
    w("")
    w("### 3.2 两构建四数（per build）")
    w("")
    w("| build | results | pass | refused | LIE | unknown | S 类 LIE |")
    w("|---|---|---|---|---|---|---|")
    for b in ("anonymous",):
        pass
    for bname, blk in sorted(by_build.items()):
        s_lie = sum(1 for r in results if r["verdict"] == "lie" and r["class"] == "S" and r["build"] == bname)
        w("| `%s` | %d | %d | %d | %d | %d | %d |"
          % (bname, blk.get("total", 0), blk.get("pass", 0), blk.get("refused", 0),
             blk.get("lie", 0), blk.get("unknown", 0), s_lie))
    w("")
    w("> `occt` 是 `default` 的 legacy 标签（同一二进制、同一 sha），报告按 family 合并进产品默认构建口径。")
    w("")
    w("### 3.3 二进制身份与稳定性")
    w("")
    w("| build | sha256 | stable_during_run |")
    w("|---|---|---|")
    for bname, info in sorted((report.get("binaries") or {}).items()):
        w("| `%s` | `%s` | %s |" % (bname, info.get("sha256"), info.get("stable_during_run")))
    w("")
    w("语料 SHA-256（`case_corpus_sha`）：`%s`。" % report.get("case_corpus_sha"))
    w("")
    w("### 3.4 register 执行覆盖（逐构建）")
    w("")
    w("| build family | results | covered open / 63 | 说明 |")
    w("|---|---|---|---|")
    for bname, blk in sorted(per_build_cov.items()):
        w("| `%s` | %d | %d/63 | %s |"
          % (bname, blk.get("results", 0), blk.get("covered_open", 0),
             "执行覆盖（case 在该构建上实际跑过）"))
    w("")
    open_ids = {row["id"] for row in reg.values() if row.get("status_now") == "open"}
    default_covered = set(per_build_cov.get("default", {}).get("covered_open_ids") or [])
    missing_default = sorted(open_ids - default_covered)
    w("union（全部构建）: %d/63；产品默认构建缺 %s。"
      % (cov.get("union_covered_open", 0), ", ".join(missing_default)))
    w("")
    w("### 3.5 负向对照台账")
    w("")
    ncc = nc.get("counts") or {}
    w("`docs/evidence/gate_s/negative_controls.json`：**%d 条对照 / %d 个 register**"
      "（%s）；覆盖要求 ≥ 63 条 → **%s**。"
      % (ncc.get("controls_total", 0), ncc.get("registers_with_control", 0),
         ", ".join("%s=%d" % (k, v) for k, v in sorted((ncc.get("by_kind") or {}).items())),
         "满足" if ncc.get("controls_total", 0) >= 63 else "不满足"))
    gaps = nc.get("gaps") or []
    if gaps:
        w("")
        w("剩余 gaps（逐条有理由与证据）：")
        w("")
        w("| register | covering case(s) | 说明 |")
        w("|---|---|---|")
        for g in gaps:
            w("| %s | %s | %s |" % (g["register_id"], ", ".join(g.get("covering_cases") or []),
                                    (g.get("why_no_control") or "").replace("|", "/")[:220]))
    w("")
    w("### 3.6 产品默认构建的 LIE 明细（%d 条，含 %d 条 S 类）" % (len(prod_lies), len(prod_lies_s)))
    w("")
    w("| case | class | register → 负责 WP | 失败断言 |")
    w("|---|---|---|---|")
    for r in sorted(prod_lies, key=lambda x: (x["class"] != "S", x["id"])):
        case = cases.get(r["id"]) or {}
        regs = case.get("register_ids") or []
        reg_cell = ", ".join("%s→%s" % (rid, wp_of(rid)) for rid in regs)
        fa = r.get("assertions") or []
        fails = "; ".join(sorted({a["type"] for a in fa if not a["ok"]}))
        w("| %s | %s | %s | %s |" % (r["id"], r["class"], reg_cell, fails))
    w("")
    w("### 3.7 解析构建残余 LIE 明细（%d 条，含 %d 条 S 类；D-034 披露项，不声称清零）"
      % (len(ana_lies), len(ana_lies_s)))
    w("")
    w("| case | class | register → 负责 WP | 失败断言 |")
    w("|---|---|---|---|")
    for r in sorted(ana_lies, key=lambda x: (x["class"] != "S", x["id"])):
        case = cases.get(r["id"]) or {}
        regs = case.get("register_ids") or []
        reg_cell = ", ".join("%s→%s" % (rid, wp_of(rid)) for rid in regs)
        fa = r.get("assertions") or []
        fails = "; ".join(sorted({a["type"] for a in fa if not a["ok"]}))
        w("| %s | %s | %s | %s |" % (r["id"], r["class"], reg_cell, fails))
    w("")
    w("## 4. 诚实边界（fixed / resolved / not_covered 三段）")
    w("")
    w("### 4.1 三个数")
    w("")
    w("| 数 | 值 | 含义 |")
    w("|---|---|---|")
    w("| **fixed** | `fixed_ratio=%s`（strict %s） | 真修好的比例（pass/total；strict 排除 required-rejection） |"
      % (report.get("fixed_ratio"), report.get("fixed_ratio_strict")))
    w("| **resolved** | `resolved_ratio=%s` | (pass + refused_non_M)/total（问题消解率，M 类拒绝不算） |"
      % report.get("resolved_ratio"))
    w("| **not_covered** | 见 §4.4/§4.5 | 未覆盖 register + 解析残余 + M 类能力缺口 + build-semantics 披露 |")
    w("")
    w("### 4.2 产品默认构建 S 类 LIE（硬门依据，%d 条）" % len(prod_lies_s))
    w("")
    if prod_lies_s:
        w("| case | register → 负责 WP | 产品默认构建观测 | 处置 |")
        w("|---|---|---|---|")
        for r in prod_lies_s:
            case = cases.get(r["id"]) or {}
            regs = case.get("register_ids") or []
            reg_cell = ", ".join("%s→%s" % (rid, wp_of(rid)) for rid in regs)
            fa = r.get("assertions") or []
            obs = "; ".join("%s: obs=%s exp=%s" % (a["type"], str(a.get("observed"))[:80], str(a.get("expected"))[:40])
                            for a in fa if not a["ok"])[:340]
            w("| %s | %s | %s | 记 LIE、不改判；%s |" % (r["id"], reg_cell, obs, "WP-SLIE 修复中（Lead 派单）"))
    else:
        w("**0 条** —— 产品默认构建无 S 类 LIE（D-034 硬门 PASS）。")
    w("")
    w("> D-034 的历史口径“产品默认 0 S-lie”是 v3 只覆盖 7/63 register 的产物；D-039 修覆盖后真实数是上表。"
      "本条是 v4 报告与 D-034 的对账，不是把旧 0 当作现状。")
    w("")
    w("### 4.3 解析构建残余（D-034 要求逐条映射负责 WP，不得声称清零）")
    w("")
    if ana_lies_s:
        w("解析构建 S 类残余 **%d 条**：" % len(ana_lies_s))
        w("")
        for r in ana_lies_s:
            case = cases.get(r["id"]) or {}
            regs = case.get("register_ids") or []
            w("- `%s` → %s" % (r["id"], ", ".join("%s（%s，%s）" % (
                rid, reg[rid].get("class"), wp_of(rid)) for rid in regs)))
        w("")
    w("另有非 S 类解析残余 %d 条（上表 §3.7）。这些是解析后端（library mode）的设计内残余，"
      "产品默认构建（shipped）的正确性以 §4.2 为准。" % (len(ana_lies) - len(ana_lies_s)))
    w("")
    w("### 4.4 build-semantics 差异（设计差异，不是产品缺陷，逐条证据）")
    w("")
    w("| case | 解析构建 | 产品默认 | 分类与证据 |")
    w("|---|---|---|---|")
    for cid, a, d in deltas:
        if a["verdict"] == "lie" and d["verdict"] == "pass":
            w("| %s | LIE | PASS | 解析后端折面近似未带 degraded 披露（解析侧残余）；产品默认真 B-Rep 正确 |" % cid)
        elif a["verdict"] == "pass" and d["verdict"] == "lie":
            w("| %s | PASS | LIE | **product-defect（shipped 路径新暴露）**，不是 build-semantics：同一请求解析构建已拒绝、产品默认返回 200 |" % cid)
        else:
            w("| %s | %s | %s | 跨构建差异（见 triage §3.4） |" % (cid, a["verdict"], d["verdict"]))
    w("| `C-AUDIT-S16-fillet-truncate` / `C-AUDIT-S16-fillet-product-no-truncation` | PASS（truncate 但标 degraded） | PASS（无截断、EXACT） | S16 = build-semantics：解析构建有 12 条/次上限且必须披露，产品默认不截断（impl-slie 观测 + 新用例）；原先的产品默认 LIE 是旧断言读 snapshot 0 + 无条件要求 degraded 造成的误判，已按 Lead 裁决改判并留档 |")
    w("")
    w("### 4.5 未覆盖的 register 条目与 M 类能力缺口")
    w("")
    w("- 产品默认构建缺 **D02 / D03 / M23**：只被 `kind:\"repo\"` 台账用例引用，产品构建无该事实的可观测入口；"
      "已在 coverage 中逐条披露，不用 repo 用例充数。其中 D02 的负向对照以 historical repo replay 给出。")
    w("- M 类 UNKNOWN（能力缺失，fail-closed，不计 resolved）：见报告 `unknown_details` %d 条。"
      % len([r for r in results if r["verdict"] == "unknown"]))
    w("- M17/M25 的 register 消解方式是契约/范围决议（D9/D10 单向桥；产品库建设不在本轮范围），"
      "无可构造的行为负向对照，见负向对照台账 gaps。")
    w("- 负向对照 gaps：M08（冻结 `face_id_stable` 断言在 pre-fix 上恒真）、R04（30 循环 handle 探针看不到泄漏路径）。")
    w("")
    w("### 4.6 其他限制")
    w("")
    w("- 本轮 prelim 运行期间共享 `target/` 被多代理并发构建；run.py 对二进制做快照 + run 后复核，本报告 `stable_during_run=true`。"
      "最终 full 将在 Lead 提供的安静窗口内用 canonical 路径重跑并记录 sha256。")
    w("- `handle_count` 是 OS 句柄计数：满语料运行观测到 ±2 噪声（单独跑 5/5 为 0），R04 阈值取实测噪声上限 2（仍能抓住每特征泄漏）。")
    w("- `repo_check` 类用例（D 类）读仓库文本，不能证明其他操作系统的运行时行为。")
    w("")
    w("## 5. 结论")
    w("")
    if len(prod_lies_s) == 0:
        w("- **硬门（D-034）PASS**：产品默认构建 S 类 LIE = 0；解析构建残余 %d 条已逐条披露并映射负责 WP。" % len(ana_lies_s))
    else:
        reg_union = sorted({rid for r in prod_lies_s for rid in (cases.get(r["id"]) or {}).get("register_ids") or []})
        w("- **硬门（D-034）FAIL**：产品默认构建 S 类 LIE = **%d**（%s），映射 %s；由 WP-SLIE 修复后重跑。"
          % (len(prod_lies_s), ", ".join(r["id"] for r in prod_lies_s), ", ".join(reg_union)))
    w("- 产品默认构建 register 执行覆盖 **%d/63**（v3 为 7/63）；负向对照 **%d 条**（≥ 覆盖 63）。"
      % (per_build_cov.get("default", {}).get("covered_open", 0), ncc.get("controls_total", 0)))
    w("- 全语料 `resolved_ratio=%s`、`fixed_ratio=%s`（strict %s）；四桶 pass %d / refused %d / LIE %d / unknown %d。"
      % (report.get("resolved_ratio"), report.get("fixed_ratio"), report.get("fixed_ratio_strict"),
         counts.get("pass", 0), counts.get("refused", 0), counts.get("lie", 0), counts.get("unknown", 0)))
    w("- 语料/仪器改动已在 `docs/evidence/gate_s/FREEZE_v4.md` 冻结；本文件与 `report_final.json` 是 X2 文档数字的唯一数据源。")
    w("")
    out = os.path.join(out_dir, "REPORT.md")
    with open(out, "w", encoding="utf-8") as fh:
        fh.write("\n".join(lines) + "\n")
    # summary
    sm = ["# WP-X1 SUMMARY（%s）" % label, "",
          "| 指标 | 值 |", "|---|---|",
          "| 产品默认构建 pass/refused/LIE/unknown | %d / %d / **%d** / %d |"
          % (product["pass"], product["refused"], product["lie"], product["unknown"]),
          "| 解析构建 pass/refused/LIE/unknown | %d / %d / %d / %d |"
          % (analytic.get("pass", 0), analytic.get("refused", 0), analytic.get("lie", 0), analytic.get("unknown", 0)),
          "| 产品默认 S 类 LIE（D-034 硬门） | **%d** |" % len(prod_lies_s),
          "| 解析 S 类残余 | %d |" % len(ana_lies_s),
          "| register 覆盖（产品默认 / 解析 / union） | %d/63 / %d/63 / %d/63 |"
          % (per_build_cov.get("default", {}).get("covered_open", 0),
             per_build_cov.get("analytic", {}).get("covered_open", 0), cov.get("union_covered_open", 0)),
          "| 负向对照条数 | %d（要求 ≥ 63） |" % ncc.get("controls_total", 0),
          "| resolved_ratio / fixed_ratio / fixed_strict | %s / %s / %s |"
          % (report.get("resolved_ratio"), report.get("fixed_ratio"), report.get("fixed_ratio_strict")),
          "| 报告 | `docs/evidence/waves/WP-X1/REPORT.md` |",
          "| 语料 sha / 二进制 sha | 见报告 §3.3 |", ""]
    with open(os.path.join(out_dir, "SUMMARY.md"), "w", encoding="utf-8") as fh:
        fh.write("\n".join(sm))
    print("wrote", out)
    print("wrote", os.path.join(out_dir, "SUMMARY.md"))


if __name__ == "__main__":
    main()
