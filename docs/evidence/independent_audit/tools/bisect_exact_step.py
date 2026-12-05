#!/usr/bin/env python
"""Bisect where the analytic STEP export loses its exact B-Rep.

Evaluates progressively longer prefixes of htc180_base_a.aether on one server and
censuses the STEP written after each prefix.  The source is truncated after the
n-th 'let' statement so each prefix is a valid model.

  python bisect_exact_step.py --exe aether-app-analytic.exe --portsrc models/htc180_base_a.aether --out out/bisect
"""
import argparse
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from driver import Server
import step_census


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    ap.add_argument("--src", required=True)
    ap.add_argument("--port", type=int, default=7995)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    src = open(a.src, encoding="utf-8").read()
    # split into statements: keep every line; find indices of lines starting with 'let '
    lines = src.split("\n")
    cut_points = [i for i, l in enumerate(lines) if l.startswith("let ")]
    srv = Server(a.exe, a.port)
    rows = []
    try:
        for n in range(1, len(cut_points) + 1):
            # truncate after the let statement that begins at cut_points[n-1]:
            # include continuation lines (starting with spaces + |> or args) until the ';'
            start = cut_points[n - 1]
            end = start
            while end < len(lines) and ";" not in lines[end]:
                end += 1
            prefix = "\n".join(lines[: end + 1]) + "\n"
            body = json.dumps({"source_code": prefix, "include_mesh": False}).encode()
            st, data = srv.req("POST", "/api/evaluate", body)
            ev = json.loads(data)
            nesteps = len(ev.get("snapshots") or [])
            label = lines[start][:60]
            err = None
            if nesteps == 0:
                err = (ev.get("evaluation") or {}).get("error", {}).get("message")
                rows.append({"n": n, "let": label, "steps": 0, "error": err})
                print("%2d %-58s steps=0 err=%s" % (n, label, (err or "")[:60]))
                continue
            try:
                st2, stp = srv.req("POST", "/api/export/stp", b"{}")
            except Exception as exc:
                rows.append({"n": n, "let": label, "steps": nesteps, "export_error": str(exc)})
                print("%2d %-58s steps=%d export failed" % (n, label, nesteps))
                continue
            path = os.path.join(a.out, "prefix%02d.stp" % n)
            open(path, "wb").write(stp)
            c = step_census.census(path)
            row = {
                "n": n,
                "let": label,
                "steps": nesteps,
                "bytes": len(stp),
                "MSB": c["counts"]["MANIFOLD_SOLID_BREP"],
                "FACETED": c["counts"]["FACETED_BREP"],
                "PLANE": c["counts"]["PLANE"],
                "CYL": c["counts"]["CYLINDRICAL_SURFACE"],
                "CONE": c["counts"]["CONICAL_SURFACE"],
                "PCURVE": c["counts"]["PCURVE"],
            }
            rows.append(row)
            print("%2d %-58s steps=%-3d MSB=%d FACETED=%d PLANE=%-5d CYL=%d CONE=%d PCURVE=%d" % (
                n, label, nesteps, row["MSB"], row["FACETED"], row["PLANE"], row["CYL"], row["CONE"], row["PCURVE"]))
    finally:
        srv.close()
    with open(os.path.join(a.out, "bisect.json"), "w") as fh:
        json.dump(rows, fh, indent=1)


if __name__ == "__main__":
    main()
