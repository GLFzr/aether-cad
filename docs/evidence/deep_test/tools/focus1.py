#!/usr/bin/env python
"""Focused probes: section-cut accuracy, sheet-metal no-op, drawing quality,
STEP structure validation, error/robustness matrix, response sizes."""
import sys, json, os, math, re, urllib.request
sys.path.insert(0, "G:/newcad/target/deep-c/tools")
import dt

OUT = "G:/newcad/target/deep-c/out/focus"
os.makedirs(OUT, exist_ok=True)
RES = {}


def sec(srv, z):
    r = srv.mcp("aether_render_section_cut", {"section_z_mm": z})
    j = (r["json"] or {}).get("result") or {}
    return {"z": z, "supported": j.get("supported"), "area": j.get("area_mm2"),
            "perim": j.get("perimeter_mm"), "contours": j.get("contour_count"),
            "open": j.get("open_polylines"), "text": (j.get("content") or [{}])[0].get("text", "")[:200]}


def main():
    srv = dt.Server(dt.EXE_DEFAULT, 7950, "default")
    try:
        # ---- section accuracy: circle and plate-with-holes ----
        src_cyl = "let c = cylinder(radius = 12.5mm, height = 100.0mm, center = [0mm, 0mm, 0mm], axis = [0mm, 0mm, 1mm]);"
        srv.evaluate(src_cyl)
        RES["section_cyl_z50"] = sec(srv, 50.0)
        RES["section_cyl_z50"]["expected_area"] = math.pi * 12.5 ** 2
        RES["section_cyl_z50"]["expected_perim"] = 2 * math.pi * 12.5

        src_plate = ("let p = box(dx = 200.0mm, dy = 150.0mm, dz = 25.0mm)",
                     "    |> drill_hole(center = [10mm, 10mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm])",
                     "    |> drill_hole(center = [190mm, 10mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm])",
                     "    |> drill_hole(center = [10mm, 140mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm])",
                     "    |> drill_hole(center = [190mm, 140mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm]);")
        srv.evaluate("\n".join(src_plate))
        RES["section_plate_z12"] = sec(srv, 12.5)
        a = 200 * 150 - 4 * math.pi * 5.5 ** 2
        RES["section_plate_z12"]["expected_area"] = a
        RES["section_plate_z12"]["expected_perim"] = 700 + 4 * 2 * math.pi * 5.5

        # ---- S5 sheet metal: what does unfold_dxf do? ----
        src_sm = open("G:/newcad/target/deep-c/models/s05_sheetmetal.aether", encoding="utf-8").read()
        ev = srv.evaluate_json(src_sm, include_mesh=False)
        sm = dt.summarize(ev)
        RES["sheetmetal"] = {
            "steps": [{"feature": s["feature"], "op": s["op"], "vol": s["vol"]} for s in sm["steps"]],
            "stp": srv.export("stp", OUT + "/sm.stp"),
            "dxf": srv.export("dxf", OUT + "/sm.dxf"),
            "step": dt.step_stats(OUT + "/sm.stp"),
        }
        # a dedicated unfold_dxf-only model
        src_unf = """let flange = sheetmetal_flange(length = 100.0mm, width = 60.0mm, thickness = 2.0mm);
let unfolded = boolean_union(base = flange, tool = flange)
    |> unfold_dxf();
"""
        ev = srv.evaluate_json(src_unf, include_mesh=False)
        u = dt.summarize(ev)
        r = srv.export("dxf", OUT + "/unfold.dxf")
        RES["unfold_only"] = {
            "http": ev["http"], "bytes": ev["bytes"],
            "eval_error": u.get("error"),
            "steps": [{"feature": s["feature"], "op": s["op"], "vol": s["vol"]} for s in u["steps"]],
            "dxf": r,
        }

        # ---- drawing quality on the bracket ----
        src_b = open("G:/newcad/target/deep-c/models/s02b_bracket_nochamfer.aether", encoding="utf-8").read()
        ev = srv.evaluate_json(src_b, include_mesh=False)
        RES["drawing"] = {}
        for kind in ("hlr_svg", "hlr_dxf"):
            p = OUT + "/draw_" + kind
            r = srv.export(kind, p)
            RES["drawing"][kind] = r
            if r["bytes"] > 0:
                if kind == "hlr_dxf":
                    RES["drawing"][kind]["dxf"] = dt.dxf_stats(p)
                else:
                    RES["drawing"][kind]["svg"] = dt.svg_stats(p)
        # multiview sheet: is it a PNG?
        r = srv.mcp("aether_render_multiview_vlm_sheet", {})
        j = (r["json"] or {}).get("result") or {}
        content = j.get("content") or []
        kinds = [c.get("type") for c in content]
        RES["multiview"] = {"keys": sorted(j.keys()), "content_types": kinds,
                            "png_bytes": j.get("png_bytes"), "w": j.get("width"), "h": j.get("height"),
                            "n_items": len(content)}
        for c in content:
            if c.get("type") == "image":
                import base64
                data = base64.b64decode(c.get("data", ""))
                open(OUT + "/multiview.png", "wb").write(data)
                RES["multiview"]["saved_bytes"] = len(data)
                RES["multiview"]["magic"] = data[:8].hex()
        # section cut SVG
        r = srv.mcp("aether_render_section_cut", {"section_z_mm": 12.5})
        j = (r["json"] or {}).get("result") or {}
        svg = j.get("svg") or ""
        open(OUT + "/section.svg", "w", encoding="utf-8").write(svg)
        RES["section_svg"] = {"bytes": len(svg), "lines": svg.count("<line"), "text": svg.count("<text"),
                              "dims": svg.count("dimension"), "head": svg[:200]}
        # bundle content keys (3MF? BOM?)
        r = srv.mcp("aether_export_manufacturing_bundle", {"part_name": "bracket", "use_ap242": True})
        j = (r["json"] or {}).get("result") or {}
        bundle = j.get("bundle") or {}
        RES["bundle"] = {"keys": sorted(bundle.keys()), "unavailable": j.get("unavailable"),
                        "sizes": {k: (len(v) if isinstance(v, str) else v) for k, v in bundle.items()}}
        for k in ("stp", "igs", "3mf", "stl", "hlr_svg", "hlr_dxf", "dxf", "sheetmetal_dxf", "igs"):
            if k in bundle and isinstance(bundle[k], str) and bundle[k]:
                open(OUT + "/bundle_" + k, "w", encoding="utf-8", errors="replace").write(bundle[k])
        RES["bundle"]["has_bom"] = any("bom" in str(k).lower() for k in bundle.keys())
        RES["bundle"]["has_3mf"] = any("3mf" in str(k).lower() for k in bundle.keys())
    finally:
        srv.close()
    dt.write_json(OUT + "/focus.json", RES)
    print(json.dumps(RES, indent=1, default=str)[:9000])


if __name__ == "__main__":
    main()
