#!/usr/bin/env python
"""Re-run a subset of the matrix after model fixes and merge into matrix_raw.json."""
import sys, json, os, io, time
sys.path.insert(0, "G:/newcad/target/deep-c/tools")
import dt
import final_run as FR

OUT = FR.OUT
M = FR.M
SUBSET = [
    ("S4", "injection moulded enclosure", "s04_injection.aether"),
    ("S4b", "injection enclosure, 0 deg draft", "s04b_injection_nodraft.aether"),
    ("S16e", "20 ribs", "s16_ribs20.aether"),
    # hole-count threshold for exact vs faceted STEP
    ("S16f", "33 holes explicit", "s16_plate33.aether"),
    ("S16g", "40 holes explicit", "s16_plate40.aether"),
]

# generate the threshold models
def gen_holes(n, name):
    lines = "\n".join(
        "    |> drill_hole(center = [%.2fmm, %.2fmm, -1mm], diameter = 5.0mm, depth = 22mm, axis = [0mm, 0mm, 1mm])"
        % (10 + 20 * (i % 10), 10 + 20 * (i // 10)) for i in range(n))
    txt = "// %d-hole plate\nlet plate = box(dx = 210.0mm, dy = %.0fmm, dz = 20.0mm)\n%s;\n" % (
        n, 20.0 * ((n + 9) // 10) + 10, lines)
    io.open(M + name, "w", encoding="utf-8").write(txt)

gen_holes(33, "s16_plate33.aether")
gen_holes(40, "s16_plate40.aether")

def main():
    old = json.load(io.open(OUT + "/matrix_raw.json", encoding="utf-8"))
    keep = [r for r in old if not (r["id"] in {s[0] for s in SUBSET})]
    new = []
    for build, exe, port in FR.BUILDS:
        srv = dt.Server(exe, port, "re" + build)
        try:
            for sid, name, model in SUBSET:
                src = open(M + model, encoding="utf-8").read()
                rec = {"id": sid, "name": name, "model": model, "build": build}
                ev = srv.evaluate_json(src, include_mesh=False)
                rec["eval"] = dt.summarize(ev)
                rec["final"] = rec["eval"]["steps"][-1] if rec["eval"]["steps"] else None
                rec["exports"] = FR.export_all(srv, model, build) if rec["final"] else {}
                st = (rec["exports"].get("stp") or {}).get("step") or {}
                print("[%s] %-6s vol=%-16s f=%-3s stp=%-9s %s" % (
                    build, sid, (rec["final"] or {}).get("vol"), (rec["final"] or {}).get("faces"),
                    (rec["exports"].get("stp") or {}).get("bytes"), st.get("brep_kind")))
                new.append(rec)
        finally:
            srv.close()
    merged = keep + new
    dt.write_json(OUT + "/matrix_raw.json", merged)
    print("merged", len(merged))

if __name__ == "__main__":
    main()
