#!/usr/bin/env python
"""Parametric rebuild sweep over the HTTP product API.

For each (param, value) it rewrites that @param default literal in the .aether
source (exactly what a workbench parameter edit does) and re-evaluates the whole
model, reporting the rebuilt volume / watertight flag / face count.

usage: python exam/tools/param_sweep.py <model.aether> <param> <value> [<param2> <value2> ...]
"""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from aether_http import Server, summarize_eval  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def set_param(src, name, value):
    pat = re.compile(r"(param\s+" + re.escape(name) + r"\s*=\s*)([-0-9.]+)(\s*mm)")
    new, n = pat.subn(lambda m: m.group(1) + ("%.6f" % value) + m.group(3), src)
    if n != 1:
        raise SystemExit("param %s not found exactly once (found %d)" % (name, n))
    return new


def main():
    model = sys.argv[1]
    original = open(model, "r", encoding="utf-8").read()
    pairs = list(zip(sys.argv[2::2], sys.argv[3::2]))
    out = []
    for name, val in pairs:
        src = set_param(original, name, float(val))
        srv = Server()
        try:
            ev = srv.evaluate(src)
        finally:
            srv.close()
        if isinstance(ev.get("evaluation"), dict) and ev["evaluation"].get("error"):
            print("%-14s = %-9s  ERROR %s" % (name, val, ev["evaluation"]["error"].get("message")))
            out.append({"param": name, "value": float(val), "error": ev["evaluation"]["error"]})
            continue
        s = summarize_eval(ev)
        last = s["steps"][-1]
        bad = [st for st in s["steps"] if not st["watertight"]]
        print("%-14s = %-9s  steps=%-3d vol=%14.3f  watertight=%s  faces=%d  nonwt_steps=%d"
              % (name, val, s["step_count"], last["vol_mm3"], last["watertight"], last["faces"], len(bad)))
        out.append({"param": name, "value": float(val), "summary": s})
    with open("exam/out/param_sweep.json","w",encoding="utf-8") as fh:
        json.dump(out, fh, indent=1)
    print("wrote exam/out/param_sweep.json")


if __name__ == "__main__":
    main()
