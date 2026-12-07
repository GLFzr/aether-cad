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


def _counts(node):
    if not isinstance(node, dict):
        return None
    c = node.get("counts") if isinstance(node.get("counts"), dict) else node
    need = ("pass", "refused", "lie", "unknown")
    if all(isinstance(c.get(k), int) for k in need):
        return {k: c[k] for k in need}
    return None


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


def load_facts():
    if not os.path.isfile(REPORT):
        raise SystemExit(f"gen_final_block: missing {os.path.relpath(REPORT, REPO)}")
    data = json.loads(io.open(REPORT, encoding="utf-8").read())
    per = data.get("per_build") or {}
    by_family = data.get("per_build_family") or {}
    product = _counts(per.get("default") or per.get("occt") or by_family.get("default"))
    analytic = _counts(per.get("analytic") or by_family.get("analytic"))
    total = _counts(data)
    facts = {
        "cases_total": _int(data, "cases_total", "total"),
        "tested_source_commit": str(data.get("tested_source_commit") or data.get("repo_head_at_run") or "")[:12],
        "total": total,
        "product": product,
        "analytic": analytic,
        "s_lie_product": _int(data, "s_lie_count_product_default", "s_lie_count_product", "s_lie_product_default"),
        "s_lie_analytic": _int(data, "s_lie_count_analytic", "s_lie_analytic"),
        "fixed_ratio": _num(data, "fixed_ratio"),
        "fixed_ratio_strict": _num(data, "fixed_ratio_strict"),
        "resolved_ratio": _num(data, "resolved_ratio"),
        "generated_at": str(data.get("generated_at") or ""),
    }
    missing = [k for k, v in facts.items() if v in (None, "") and k not in ("total",)]
    if missing:
        raise SystemExit("gen_final_block: report_final.json is missing fields: " + ", ".join(missing))
    return facts


def render(facts):
    fmt = lambda c: (f"pass {c['pass']} / refused {c['refused']} / lie {c['lie']} / unknown {c['unknown']}"
                     if c else "MISSING")
    lines = [
        "**Gate-S 最终测量（自动生成，禁止手改；数据源 `docs/evidence/gate_s/report_final.json`）**",
        "",
        f"- 用例数 {facts['cases_total']}；被测源码 `{facts['tested_source_commit']}`；生成于 `{facts['generated_at']}`",
        f"- 产品默认构建（硬门口径）：{fmt(facts['product'])}，**S 类 lie = {facts['s_lie_product']}**",
        f"- 解析构建（库级非默认路径）：{fmt(facts['analytic'])}，S 类 lie = {facts['s_lie_analytic']}",
        f"- 全量：{fmt(facts['total'])}",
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
