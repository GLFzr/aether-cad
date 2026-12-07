#!/usr/bin/env python
"""Verify the AUTO:gate-s-final block in docs/PHASE16_REPORT.md matches report_final.json.

This is the machine check for HANDOVER 6.3 criterion 5 (the four Gate-S numbers in the narrative
must equal report_final.json). Exit 0 = consistent; exit 1 = drift or missing artifacts.

Usage: python tools/docs_gate/check_final_consistency.py
"""
from __future__ import annotations

import io
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import gen_final_block as gen  # noqa: E402


def main():
    if not os.path.isfile(gen.REPORT):
        print("[FAIL] missing docs/evidence/gate_s/report_final.json")
        return 1
    if not os.path.isfile(gen.DOC):
        print("[FAIL] missing docs/PHASE16_REPORT.md")
        return 1
    try:
        rendered = gen.render(gen.load_facts())
    except SystemExit as exc:  # missing/invalid facts are a hard failure, never a pass
        print(f"[FAIL] {exc}")
        return 1
    text = io.open(gen.DOC, encoding="utf-8").read()
    try:
        _head, current, _tail = gen.split_doc(text)
    except SystemExit as exc:
        print(f"[FAIL] {exc}")
        return 1
    current = current.strip("\n")
    if current == rendered:
        print("[PASS] docs/PHASE16_REPORT.md gate-s-final block == docs/evidence/gate_s/report_final.json")
        return 0
    print("[FAIL] PHASE16_REPORT.md gate-s-final block drifted from report_final.json")
    print("--- document ---")
    print(current)
    print("--- report_final.json renders as ---")
    print(rendered)
    return 1


if __name__ == "__main__":
    sys.exit(main())
