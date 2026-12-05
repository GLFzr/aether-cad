#!/usr/bin/env python
"""Parameter sweep for the HTC-180 exam.

Applies textual parameter overrides to a .aether source, runs each through the
shipped HTTP API and reports volume / watertight / per-step warnings, plus the
closed-form prediction of the volume change where one exists.

  python sweep.py --exe EXE --src model.aether --port 7990 \
      --set wall=2.8mm --set draft_deg=2.0 --set height=34.0mm
"""
import argparse
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from driver import Server, summarize_eval

D2R = 3.141592653589793 / 180.0


def apply_sets(src, sets):
    out = src
    for name, value in sets:
        pat = re.compile(r"(param\s+%s\s*=\s*)([-0-9.]+)(\s*mm)?" % re.escape(name))
        if not pat.search(out):
            raise SystemExit("parameter %s not found in source" % name)
        out = pat.sub(lambda m: m.group(1) + value, out, count=1)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    ap.add_argument("--src", required=True)
    ap.add_argument("--port", type=int, default=7990)
    ap.add_argument("--set", action="append", default=[], help="name=value pairs (bare numbers, no unit)")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    os.makedirs(args.out, exist_ok=True)
    base = open(args.src, "r", encoding="utf-8").read()
    sets = [tuple(s.split("=", 1)) for s in args.set]
    variants = [("baseline", [])] + [(" ".join("%s=%s" % s for s in [x]), [x]) for x in sets]
    report = {"src": args.src, "variants": []}
    port = args.port
    for label, s in variants:
        src = apply_sets(base, s) if s else base
        name = re.sub(r"[^A-Za-z0-9_.=-]+", "_", label)
        srv = Server(args.exe, port)
        port += 1
        try:
            body = json.dumps({"source_code": src, "include_mesh": False}).encode("utf-8")
            st, data = srv.req("POST", "/api/evaluate", body)
            ev = json.loads(data)
            summ = summarize_eval(ev)
            last = summ["steps"][-1] if summ["steps"] else {}
            warns = [
                {"i": x["i"], "feature": x["feature"], "warning": x["warning"]}
                for x in summ["steps"]
                if x.get("warning")
            ]
            rec = {
                "label": label,
                "params_applied": s,
                "steps": summ["step_count"],
                "volume_mm3": last.get("vol_after"),
                "watertight": last.get("watertight"),
                "nfaces": last.get("nfaces"),
                "error": summ["error"],
                "warnings": warns,
                "step_ms": [x["ms"] for x in summ["steps"]],
                "total_step_ms": round(sum((x["ms"] or 0.0) for x in summ["steps"]), 1),
            }
            print("%-24s steps=%-3d V=%12.3f wt=%s err=%s warns=%d total_step_ms=%.0f"
                  % (label, rec["steps"], rec["volume_mm3"] or 0.0, rec["watertight"], rec["error"], len(warns), rec["total_step_ms"]))
        finally:
            srv.close()
        report["variants"].append(rec)
    json.dump(report, open(os.path.join(args.out, "sweep.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
