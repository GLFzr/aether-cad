#!/usr/bin/env python
"""Assemble matrix.json from the raw phase outputs + independent expected values."""
import json, io, math, os, sys
sys.path.insert(0, "G:/newcad/target/deep-c/tools")
import verify_math as V

OUT = "G:/newcad/target/deep-c/out/final"
DOC = "G:/newcad/docs/evidence/deep_test"

raw = json.load(io.open(OUT + "/matrix_raw.json", encoding="utf-8"))
rob = json.load(io.open(OUT + "/robustness.json", encoding="utf-8"))
perf = json.load(io.open(OUT + "/perf.json", encoding="utf-8"))
sweep = json.load(io.open(OUT + "/sweep.json", encoding="utf-8"))
anal = json.load(io.open(OUT + "/analysis.json", encoding="utf-8"))
focus = json.load(io.open("G:/newcad/target/deep-c/out/focus/focus.json", encoding="utf-8"))
mcpd = json.load(io.open("G:/newcad/target/deep-c/out/mcp/mcp_detail.json", encoding="utf-8"))

s01 = V.shaft_components()
s02 = V.bracket()
s03b = V.cast(None)
s07 = V.impeller()
s08 = V.gear()
s09 = V.frame()
s09b = V.frame_gusset()
s10d = V.asm_interf()
mc4 = V.injection()
mc4b = V.injection(0.0)

EXPECTED = {
    "S1": s01["total"], "S1b": s01["ref_total"],
    "S2b": s02["total"],
    "S3b": 1736537.320567639,   # see note: exact 80.0 mm finished height after stock cut
    "S4": mc4["volume"], "S4b": mc4b["volume"],
    "S5": 33326.30444801921,
    "S6b": None,  # computed below by z-slab integration
    "S7": s07["total"],
    "S8": s08["total"], "S8b": 70001.31875378618, "S8c": V.spline()["total"],
    "S9": s09["total"], "S9b": s09b["total"], "S9c": 304000.0,
    "S10": 64000.0, "S10b": 128000.0, "S10d": s10d["expected"],
    "S16b": V.plate50(), "S16c": V.plate50(),
    "S16d": V.pattern48()["clamped32"],
    "S16e": 47280.0,
    "S16f": 210 * 90 * 20 - 33 * math.pi * 6.25 * 20,
    "S16g": 210 * 90 * 20 - 40 * math.pi * 6.25 * 20,
    "S16h": 210 * 90 * 20 - 32 * math.pi * 6.25 * 20,
    "S16a": 200 * 150 * 50 - 28 * math.pi * 9.0 * 50.0,
}
# manifold reference via numeric z-slab integration
try:
    EXPECTED["S6b"] = V.manifold_ref()["boolean_volume"]
except Exception as e:
    EXPECTED["S6b"] = None

rows = []
for rec in raw:
    sid = rec["id"]
    ev = rec.get("eval") or {}
    fin = rec.get("final") or {}
    ex = rec.get("exports") or {}
    st = (ex.get("stp") or {}).get("step") or {}
    stl = (ex.get("stl") or {}).get("stl") or {}
    dxf = (ex.get("hlr_dxf") or {}).get("dxf") or {}
    row = {
        "scenario": sid,
        "name": rec["name"],
        "model": rec["model"],
        "build": rec["build"],
        "http": ev.get("http"),
        "error": ev.get("error"),
        "steps": ev.get("step_count"),
        "volume": fin.get("vol"),
        "area": fin.get("area"),
        "com": fin.get("com"),
        "bbox": [fin.get("bbox_min"), fin.get("bbox_max")],
        "watertight": fin.get("watertight"),
        "faces": fin.get("faces"),
        "face_kinds": fin.get("face_kinds"),
        "edges": fin.get("edges"),
        "eval_secs": ev.get("secs"),
        "payload_bytes": ev.get("bytes"),
        "step": {"bytes": (ex.get("stp") or {}).get("bytes"), "http": (ex.get("stp") or {}).get("http"),
                 "kind": st.get("brep_kind"), "schema": st.get("schema"),
                 "manifold": st.get("MANIFOLD_SOLID_BREP"), "faceted": st.get("FACETED_BREP"),
                 "planes": st.get("PLANE"), "cyls": st.get("CYLINDRICAL_SURFACE"),
                 "spheres": st.get("SPHERICAL_SURFACE"), "tori": st.get("TOROIDAL_SURFACE"),
                 "bspline": st.get("B_SPLINE_SURFACE"), "pcurve_like": st.get("PCURVE_like"),
                 "advanced_faces": st.get("ADVANCED_FACE"), "closed_shells": st.get("CLOSED_SHELL"),
                 "dangling_refs": st.get("dangling_refs"), "units_mm": st.get("units_mm"),
                 "has_PMI": st.get("has_PMI"), "nauo": st.get("nauo")},
        "iges": {"bytes": (ex.get("igs") or {}).get("bytes"), "http": (ex.get("igs") or {}).get("http")},
        "stl": {"bytes": (ex.get("stl") or {}).get("bytes"), "tris": stl.get("tris"),
                "volume": stl.get("volume"), "boundary_edges": stl.get("boundary_edges"),
                "nonmanifold_edges": stl.get("nonmanifold_edges"),
                "euler": stl.get("euler_char"), "watertight": stl.get("watertight_mesh")},
        "dxf": {"bytes": (ex.get("dxf") or {}).get("bytes")},
        "hlr_svg": {"bytes": (ex.get("hlr_svg") or {}).get("bytes")},
        "hlr_dxf": {"bytes": (ex.get("hlr_dxf") or {}).get("bytes"),
                    "entities": dxf.get("entities"), "dims": dxf.get("has_DIMENSION"),
                    "text": dxf.get("has_TEXT"), "insert": dxf.get("has_INSERT")},
        "expected_volume": EXPECTED.get(sid),
        "rel_error": ((fin.get("vol") - EXPECTED[sid]) / EXPECTED[sid]
                      if (EXPECTED.get(sid) and fin.get("vol") is not None) else None),
    }
    rows.append(row)

doc = {
    "generated": "2026-12-05",
    "binaries": {"default": "G:/newcad/target/audit-a/aether-app-analytic.exe",
                 "occt": "G:/newcad/target/audit-a/aether-app-occt.exe"},
    "method": "HTTP product API only: POST /api/evaluate, /api/export/{stp,igs,stl,dxf,hlr_svg,hlr_dxf}, /api/mcp",
    "expected_volume_notes": {
        "s01_s02_s07_s08_s09": "closed form (cylinders/prisms/polygon shoelace)",
        "s03b": "drafted-prism integral with measured kernel draft convention (tan(draft)/sqrt(2)) minus core/bore/holes",
        "s04_s04b": "40M-sample Monte-Carlo CSG integration (sigma=0.003%)",
        "s06b": "z-slab area integration of three perpendicular D20 bores",
    },
    "rows": rows,
    "robustness": rob,
    "performance": perf,
    "param_sweep": sweep,
    "analysis": anal,
    "focus": focus,
    "mcp": mcpd,
    "expected_master": {k: v for k, v in EXPECTED.items()},
}

os.makedirs(DOC, exist_ok=True)
io.open(OUT + "/matrix.json", "w", encoding="utf-8").write(json.dumps(doc, indent=1, ensure_ascii=False))
io.open(DOC + "/matrix.json", "w", encoding="utf-8").write(json.dumps(doc, indent=1, ensure_ascii=False))
print("wrote matrix.json rows=", len(rows))
print("EXPECTED S6b =", EXPECTED["S6b"])
# compact verification table
seen = {}
for r in rows:
    key = r["scenario"]
    seen.setdefault(key, {})[r["build"]] = r
print("\n%-6s %-14s %-14s %-14s %-10s %-8s" % ("id", "expected", "default vol", "occt vol", "rel err(def)", "stp def/occt"))
for k, v in seen.items():
    d = v.get("default"); o = v.get("occt")
    if not d: continue
    exp = d.get("expected_volume")
    de = d.get("rel_error"); oe = o.get("rel_error") if o else None
    print("%-6s %-14s %-14s %-14s %-12s %s/%s" % (
        k, ("%.3f" % exp) if exp else "-", ("%.3f" % d["volume"]) if d["volume"] is not None else str(d["error"] and "ERR"),
        ("%.3f" % o["volume"]) if o and o["volume"] is not None else (o and o.get("error") and "ERR"),
        ("%+.2e" % de) if de is not None else "-",
        (d["step"]["kind"] or "-"), (o["step"]["kind"] if o else "-")))
