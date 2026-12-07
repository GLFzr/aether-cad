#!/usr/bin/env python
"""Render the final Gate-S number block in docs/PHASE16_REPORT.md (WP-X1 -> WP-X2 consistency).

The block is between the markers

    <!-- AUTO:gate-s-final -->
    ...
    <!-- /AUTO:gate-s-final -->

and is derived **only** from docs/evidence/gate_s/report_final.json; nothing is hand-written.
`check_final_consistency.py` re-renders the block and fails when the document differs, which is
how criterion 5 of docs/PHASE16_HANDOVER.md 6.3 ("the four numbers of report_final.json must match
the narrative") is machine-checked instead of eyeballed.

Usage: python tools/docs_gate/gen_final_block.py [--dry-run]
"""
from __future__ import annotations

import argparse
import io
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
REPORT = os.path.join(REPO, "docs", "evidence", "gate_s", "report_final.json")
DOC = os.path.join(REPO, "docs", "PHASE16_REPORT.md")
START = "<!-- AUTO:gate-s-final -->"
END = "<!-- /AUTO:gate-s-final -->"


def _int(data, *keys):
    for k in keys:
        v = data.get(k)
        if isinstance(v, int) and not isinstance(v, bool):
            return v
    return None


def _num(data, *keys):
    for k in keys:
        v = data.get(k)
        if isinstance(v, (int, float)) and not isinstance(v, bool):
            return float(v)
    return None


def _sum_counts(*nodes):
    keys = ("pass", "refused", "lie", "unknown")
    if not nodes or any(not isinstance(n, dict) or any(not isinstance(n.get(k), int) for k in keys) for n in nodes):
        return None
    return {k: sum(n[k] for n in nodes) for k in keys}


def load_facts():
    if not os.path.isfile(REPORT):
        raise SystemExit(f"gen_final_block: missing {os.path.relpath(REPORT, REPO)}")
    data = json.loads(io.open(REPORT, encoding="utf-8").read())
    by_build = data.get("counts_by_build") or {}
    # legacy `occt` label is the same shipped binary as `default` (D-032): sum into the product family.
    product = _sum_counts(by_build.get("default"), by_build.get("occt"))
    analytic = by_build.get("analytic")
    total = data.get("counts")
    coverage = data.get("register_coverage") or {}
    per_build_cov = coverage.get("per_build") or {}
    facts = {
        "cases_total": _int(data, "cases_total"),
        "tested_source_commit": str(data.get("tested_source_commit") or "")[:12],
        "mode": str(data.get("mode") or ""),
        "corpus_sha": str(data.get("case_corpus_sha") or "")[:12],
        "total": total,
        "product": product,
        "analytic": analytic,
        "s_lie_product": _int(data, "s_lie_count_product_default"),
        "s_lie_analytic": _int(data, "s_lie_count_analytic"),
        "hard_gate_passed": bool((data.get("hard_gate") or {}).get("passed")),
        "cov_default": (per_build_cov.get("default") or {}).get("covered_open"),
        "cov_analytic": (per_build_cov.get("analytic") or {}).get("covered_open"),
        "cov_union": coverage.get("union_covered_open"),
        "cov_total": coverage.get("open_register_total"),
        "fixed_ratio": _num(data, "fixed_ratio"),
        "fixed_ratio_strict": _num(data, "fixed_ratio_strict"),
        "resolved_ratio": _num(data, "resolved_ratio"),
        "generated_at": str(data.get("generated_at") or ""),
    }
    missing = [k for k, v in facts.items() if v in (None, "")]
    if missing:
        raise SystemExit("gen_final_block: report_final.json is missing fields: " + ", ".join(missing))
    return facts


def render(facts):
    fmt = lambda c: (f"pass {c['pass']} / refused {c['refused']} / lie {c['lie']} / unknown {c['unknown']}"
                     if c else "MISSING")
    gate = "PASS（产品默认 S 类 lie = 0）" if facts["hard_gate_passed"] else "FAIL"
    lines = [
        "**Gate-S 最终测量（自动生成，禁止手改；数据源 `docs/evidence/gate_s/report_final.json`）**",
        "",
        f"- {facts['mode']} 档、{facts['cases_total']} 条结果；被测源码 `{facts['tested_source_commit']}`；"
        f"语料 sha `{facts['corpus_sha']}`；生成于 `{facts['generated_at']}`",
        f"- 产品默认构建 family（硬门口径，D-034）：{fmt(facts['product'])}，**S 类 lie = {facts['s_lie_product']}** → "
        f"硬门 **{gate}**",
        f"- 解析构建（库级非默认路径，逐条披露、不声称清零）：{fmt(facts['analytic'])}，"
        f"S 类残余 = {facts['s_lie_analytic']}",
        f"- 全量：{fmt(facts['total'])}",
        f"- register 覆盖（open {facts['cov_total']} 条）：产品默认 {facts['cov_default']} / "
        f"解析 {facts['cov_analytic']} / union {facts['cov_union']}",
        f"- fixed_ratio {facts['fixed_ratio']:.4f}、fixed_ratio_strict {facts['fixed_ratio_strict']:.4f}、"
        f"resolved_ratio {facts['resolved_ratio']:.4f}",
    ]
    return "\n".join(lines)


def split_doc(text):
    i = text.find(START)
    j = text.find(END)
    if i < 0 or j < 0 or j < i:
        raise SystemExit("gen_final_block: markers not found in docs/PHASE16_REPORT.md")
    return text[: i + len(START)], text[i + len(START): j], text[j:]


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args(argv)
    rendered = render(load_facts())
    text = io.open(DOC, encoding="utf-8").read()
    head, _old, tail = split_doc(text)
    updated = head + "\n" + rendered + "\n" + tail
    changed = updated != text
    print(("[updated] " if changed else "[unchanged] ") + os.path.relpath(DOC, REPO))
    if changed and not args.dry_run:
        io.open(DOC, "w", encoding="utf-8", newline="\n").write(updated)
    return 0


if __name__ == "__main__":
    sys.exit(main())
