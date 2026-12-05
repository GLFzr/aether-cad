#!/usr/bin/env python
import sys, json
sys.path.insert(0, "G:/newcad/target/deep-c/tools")
import dt

SRC = """
let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);
"""
srv = dt.Server(dt.EXE_DEFAULT, 7901, "def")
try:
    st, data, t = srv.evaluate(SRC, include_mesh=False)
    j = json.loads(data)
    print(json.dumps(j, indent=1)[:6000])
finally:
    srv.close()
