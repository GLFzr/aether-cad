#!/usr/bin/env python
import sys, json
sys.path.insert(0, "G:/newcad/target/deep-c/tools")
import dt

SRC = """
let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);
"""

srv = dt.Server(dt.EXE_DEFAULT, 7901, "def")
try:
    ev = srv.evaluate_json(SRC, include_mesh=False)
    print("http", ev["http"], "bytes", ev["bytes"], "secs", ev["secs"])
    s = dt.summarize(ev)
    print(json.dumps({k: v for k, v in s.items() if k != "steps"}, indent=1)[:3000])
    print("STEPS", json.dumps(s["steps"], indent=1)[:2000])
    # full payload size
    ev2 = srv.evaluate_json(SRC, include_mesh=True)
    print("full payload bytes:", ev2["bytes"])
    for kind in ("stp", "igs", "stl", "dxf", "hlr_svg", "hlr_dxf"):
        r = srv.export(kind, "G:/newcad/target/deep-c/out/smoke_" + kind)
        print(kind, r["http"], r["bytes"], r["head"][:80].replace("\n", " "))
finally:
    srv.close()
