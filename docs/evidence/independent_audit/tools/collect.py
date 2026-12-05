#!/usr/bin/env python
"""Collect every measurement of the HTC-180 exam into one compact JSON + console table.

Reads the artifacts written by tools/driver.py, tools/stl_analyze.py and
tools/step_census.py under ../out and re-derives the numbers used in EXAM_RESULT.md.
"""
import json
import math
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
B = os.path.dirname(HERE)
OUT = os.path.join(B, "out")
D2R = math.pi / 180.0


def load(p):
    try:
        return json.load(open(p, "r", encoding="utf-8"))
    except Exception as e:
        return {"__missing__": str(e)}


def report(name):
    return load(os.path.join(OUT, name, "report.json"))


def mcp(name, label):
    return load(os.path.join(OUT, name, "mcp_%s.json" % label))


def stl(name):
    p = os.path.join(OUT, name, "part.stl")
    if not os.path.exists(p):
        return None
    r = subprocess.run([sys.executable, os.path.join(HERE, "stl_analyze.py"), p], capture_output=True, text=True)
    try:
        return json.loads(r.stdout)
    except Exception:
        return None


def step(name):
    p = os.path.join(OUT, name, "part.stp")
    if not os.path.exists(p):
        return None
    r = subprocess.run([sys.executable, os.path.join(HERE, "step_census.py"), p], capture_output=True, text=True)
    try:
        return json.loads(r.stdout)
    except Exception:
        return None


def sec(name, label):
    r = mcp(name, label)
    res = r.get("result") or {}
    if not res.get("supported", True):
        return {"unsupported": res.get("content", [{}])[0].get("text", "")[:160]}
    return {
        "z": res.get("section_z_mm"),
        "area": res.get("area_mm2"),
        "perimeter": res.get("perimeter_mm"),
        "contours": res.get("contour_count"),
        "bbox": [res.get("bbox_min_mm"), res.get("bbox_max_mm")],
    }


def main():
    data = {}
    # ---- models -----------------------------------------------------------
    for name in ("default_base_a", "default_base", "default_cover", "default_pcb", "occt_base_a", "occt_cover"):
        rep = report(name)
        ev = rep.get("evaluate", {})
        summ = ev.get("summary", {})
        steps = summ.get("steps", [])
        s = stl(name)
        c = step(name)
        data[name] = {
            "wall_ms": ev.get("wall_ms"),
            "step_count": summ.get("step_count"),
            "final_volume": steps[-1]["vol_after"] if steps else None,
            "final_watertight": steps[-1]["watertight"] if steps else None,
            "relative_radius": steps[-1]["vol_after"] / 93676.0 if steps and steps[-1]["vol_after"] else 0,
            "eval_error": summ.get("error"),
            "stl": {k: s[k] for k in ("volume_mm3", "surface_area_mm2", "centroid_mm", "inertia_centroidal_mm5",
                                      "triangles", "closed_2manifold", "non_manifold_edges", "boundary_edges",
                                      "bbox_min_mm", "bbox_max_mm")} if s else None,
            "step": {k: c["counts"][k] for k in (
                "MANIFOLD_SOLID_BREP", "FACETED_BREP", "ADVANCED_FACE", "PLANE", "CYLINDRICAL_SURFACE",
                "CONICAL_SURFACE", "PCURVE", "SEAM_CURVE", "DIMENSIONAL_SIZE",
                "GEOMETRIC_TOLERANCE")} | {"schema": (c["schema"] or ["?"])[0][:32], "products": c["products"],
                                           "bytes": c["bytes"]} if c else None,
            "warnings": [w for w in (steps[-1].get("warning") if steps else None,) if w],
        }

    # last-step warnings per model (keep full healing_warning of the last step)
    for name in ("default_base",):
        rep = report(name)
        for s in rep["evaluate"]["summary"]["steps"]:
            if s.get("warning"):
                data.setdefault("fillet_warnings", []).append(
                    {"step": s["i"], "requested": s["warning"].get("requested_value_mm"),
                     "fallback": s["warning"].get("fallback_value_mm"), "reason": s["warning"].get("reason")})

    # ---- section cuts -----------------------------------------------------
    data["sections"] = {
        "base_a_z10": sec("default_base_a", "z10"),
        "base_a_z25": sec("default_base_a", "z25"),
        "base_a_z29p5": sec("default_base_a", "z29p5"),
        "base_prod_z10": sec("default_base", "z10"),
        "base_prod_z25": sec("default_base", "z25"),
        "cover_z29p7": sec("default_cover", "z29p7"),
        "cover_z32": sec("default_cover", "z32"),
        "cover_z37p5": sec("default_cover", "z37p5"),
        "asm_z29p7": sec("default_asm", "z29p7"),
        "asm_z28p5": sec("default_asm", "z28p5"),
    }

    # ---- DFM / health -----------------------------------------------------
    def dfm(name):
        r = mcp(name, "dfm_mold")
        res = r.get("result") or {}
        return {"count": res.get("violation_count"), "codes": [v["code"] for v in res.get("violations", [])],
                "messages": [v["message"] for v in res.get("violations", [])]}

    def health(name):
        r = mcp(name, "health")
        res = r.get("result") or {}
        return {"count": res.get("issue_count"), "issues": [{"code": i["code"], "step": i["step_index"],
                                                             "msg": i["message"][:160]} for i in res.get("issues", [])]}

    data["dfm"] = {n: dfm(n) for n in ("default_base_a", "default_base", "default_cover")}
    data["health"] = {n: health(n) for n in ("default_base_a", "default_base", "default_cover", "default_asm")}

    # ---- assembly ---------------------------------------------------------
    def inter(name, label):
        rep = report(name)
        steps = rep["evaluate"]["summary"]["steps"]
        print("[asm]", name, "steps", len(steps))
        return None

    for n in ("default_asm", "default_asm_inj", "default_asm_inj2", "p_inter_asm_simple", "p_inter_fillet", "p_inter_toy"):
        rep = report(n)
        steps = rep["evaluate"]["summary"]["steps"]
        data.setdefault("assembly", {})[n] = [
            {"i": s["i"], "feature": s["feature"], "op": s["op"], "V": s["vol_after"]}
            for s in steps if s["op"] in ("BooleanIntersect",)
        ]

    # ---- sweep ------------------------------------------------------------
    sw = load(os.path.join(OUT, "sweep_base", "sweep.json"))
    data["sweep"] = sw

    # ---- step / drawing exports ------------------------------------------
    for n in ("default_base_a", "default_cover"):
        p = os.path.join(OUT, n, "part.svg")
        if os.path.exists(p):
            txt = open(p, encoding="utf-8", errors="replace").read()
            data.setdefault("drawings", {})[n] = {
                "svg_bytes": len(txt),
                "svg_lines": txt.count("<line"),
                "svg_texts": txt.count("<text"),
                "svg_circles": txt.count("<circle"),
            }
        p = os.path.join(OUT, n, "part_hlr.dxf")
        if os.path.exists(p):
            txt = open(p, encoding="utf-8", errors="replace").read()
            data.setdefault("drawings", {}).setdefault(n, {})["dxf_dimension"] = txt.count("DIMENSION")
            data["drawings"][n]["dxf_text"] = txt.count("\nTEXT")
            data["drawings"][n]["dxf_line"] = txt.count("\nLINE")
            data["drawings"][n]["dxf_circle"] = txt.count("\nCIRCLE")
            data["drawings"][n]["dxf_bytes"] = len(txt)

    # ---- bundle -----------------------------------------------------------
    for n in ("default_cover",):
        r = mcp(n, "bundle")
        res = r.get("result") or {}
        data.setdefault("bundle", {})[n] = {
            "unavailable": list((res.get("unavailable") or {}).keys()),
            "igs_surfaces": res.get("igs_surface_count"),
            "has_stp": bool(res.get("stp")),
        }

    json.dump(data, open(os.path.join(B, "out", "SUMMARY.json"), "w"), indent=1)
    # console digest
    print("\n=== mass properties (STL integration, unit density) ===")
    for n in ("default_base_a", "default_base", "default_cover", "default_pcb", "occt_base_a"):
        d = data[n]
        s = d["stl"]
        if not s:
            continue
        print("%-14s V=%11.3f kernelV=%11.3f  dV=%+.4f%%  m@1.15=%.2f g  CoM=(%.3f,%.3f,%.3f)  wt=%s" % (
            n, s["volume_mm3"], d["final_volume"] or 0,
            100 * ((s["volume_mm3"] - (d["final_volume"] or 1)) / (d["final_volume"] or 1)),
            s["volume_mm3"] * 1.15 / 1000.0, *s["centroid_mm"], s["closed_2manifold"]))
    print("\n=== STEP census ===")
    for n in ("default_base_a", "default_base", "default_cover", "occt_base_a", "occt_cover"):
        d = data[n]["step"]
        if not d:
            continue
        print("%-14s %-34s MSB=%d FACETED=%d ADV=%d PLANE=%d CYL=%d CONE=%d PCURVE=%d DIM=%d" % (
            n, d["schema"][:34], d["MANIFOLD_SOLID_BREP"], d["FACETED_BREP"], d["ADVANCED_FACE"],
            d["PLANE"], d["CYLINDRICAL_SURFACE"], d["CONICAL_SURFACE"], d["PCURVE"], d["DIMENSIONAL_SIZE"]))
    print("\n=== assembly intersections ===")
    for n, rows in data["assembly"].items():
        print("%-22s %s" % (n, [(r["i"], r["V"]) for r in rows]))
    print("\n=== drawings ===")
    print(json.dumps(data.get("drawings", {}), indent=1))
    print("\n=== dfm ===")
    print(json.dumps(data["dfm"], indent=1)[:2000])
    print("\n=== health ===")
    print(json.dumps(data["health"], indent=1)[:2000])


if __name__ == "__main__":
    main()
