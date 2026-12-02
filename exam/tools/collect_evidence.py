#!/usr/bin/env python
"""Collect every measured number of the industrial-challenge attempt into one JSON
plus a compact console table.  Nothing here trusts a kernel log line: volumes and
inertia are recomputed from the exported STL, STEP files are parsed independently.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)

from verify_artifacts import stl_report, step_report  # noqa: E402

OUT = os.path.join(ROOT, "exam", "out")
RHO_CAST_IRON = 7.2e-6      # kg/mm^3  (HT250, 7.2 g/cm^3)
RHO_STEEL = 7.85e-6         # kg/mm^3  (42CrMo4)


def main():
    final = json.load(open(os.path.join(OUT, "final_session.json"), encoding="utf-8"))
    by_label = {}
    for row in final:
        by_label.setdefault(row["step"], []).append(row.get("result", row))

    data = {"parts": {}, "tables": {}}
    kernel = {
        "housing": (by_label["housing"][0]["steps"][-1], RHO_CAST_IRON, "HT250"),
        "cover": (by_label["cover"][0]["steps"][-1], RHO_CAST_IRON, "HT250"),
        "shaft": (by_label["shaft"][0]["steps"][-1], RHO_STEEL, "42CrMo4"),
    }
    for name, (snap, rho, mat) in kernel.items():
        stl = os.path.join(OUT, name + ".stl")
        stp = os.path.join(OUT, name + ".stp")
        mesh = stl_report(stl)
        step = step_report(stp)
        vol = snap["vol_mm3"]
        rec = {
            "kernel": {
                "volume_mm3": vol,
                "surface_area_mm2": snap["area_mm2"],
                "com_mm": snap["com_mm"],
                "bbox_mm": snap["bbox"],
                "faces": snap["faces"],
                "edges": snap["edges"],
                "triangles": snap["tris"],
                "watertight": snap["watertight"],
                "steps": by_label[name][0]["step_count"],
            },
            "mesh": {
                "volume_mm3": mesh["volume_mm3"],
                "surface_area_mm2": mesh["surface_area_mm2"],
                "centroid_mm": mesh["centroid_mm"],
                "non_manifold_edges": mesh["non_manifold_edges"],
                "triangles": mesh["triangles"],
                "inertia_principal_mm5": mesh["inertia_principal_mm5"],
            },
            "step": step,
            "material": material_block(mat, rho, vol, mesh),
        }
        rec["volume_error_pct"] = 100.0 * (mesh["volume_mm3"] - vol) / vol
        data["parts"][name] = rec

        print("== %s  (%s, rho=%.3g kg/mm^3)" % (name, mat, rho))
        print(
            "   kernel  V=%14.3f mm3   A=%11.2f mm2   CoM=(%.4f, %.4f, %.4f)  faces=%d edges=%d tris=%d wt=%s"
            % (vol, snap["area_mm2"], *snap["com_mm"], snap["faces"], snap["edges"], snap["tris"], snap["watertight"])
        )
        print(
            "   STL     V=%14.3f mm3   (%+.3f %%)  A=%11.2f   non-manifold edges=%d"
            % (mesh["volume_mm3"], rec["volume_error_pct"], mesh["surface_area_mm2"], mesh["non_manifold_edges"])
        )
        print(
            "   STEP    schema=%s  MSB=%d FACETED=%d ADVANCED_FACE=%d PCURVE=%d CYL=%d PLANE=%d BSPLINE_CURVE=%d dims=%d"
            % (
                step["_file_schema"],
                step["MANIFOLD_SOLID_BREP"],
                step["FACETED_BREP"] - step["FACETED_BREP_SHAPE_REPRESENTATION"] * 0,
                step["ADVANCED_FACE"],
                step["PCURVE"],
                step["CYLINDRICAL_SURFACE"],
                step["PLANE"],
                step["B_SPLINE_CURVE_WITH_KNOTS"],
                step["DIMENSIONAL_SIZE"] + step["DIMENSIONAL_SIZE_WITH_PATH"],
            )
        )
        print(
            "   mass=%.3f kg   inertia(principal, kg*mm^2)=(%.6g, %.6g, %.6g)"
            % (rec["material"]["mass_kg"], *rec["material"]["inertia_principal_kg_mm2"])
        )

    # ---- interference cases -------------------------------------------------
    for f in ["asm_interference_injected.stl"]:
        p = os.path.join(OUT, f)
        if os.path.exists(p):
            m = stl_report(p)
            data["tables"]["interference_injected_mesh"] = m
            print("== interference solid (%s): V=%.3f mm3, non-manifold=%d" % (f, m["volume_mm3"], m["non_manifold_edges"]))

    # ---- section cuts ------------------------------------------------------
    sec = {}
    for row in by_label.get("mcp:aether_render_section_cut", []):
        sec[str(row["section_z_mm"])] = {
            "area_mm2": row["area_mm2"],
            "perimeter_mm": row["perimeter_mm"],
            "contours": row["contour_count"],
            "segments": row["segment_count"],
        }
    data["tables"]["sections"] = sec
    print("== sections:", json.dumps(sec))

    # ---- DFM ---------------------------------------------------------------
    dfm = {}
    for row in by_label.get("mcp:aether_check_dfm_manufacturability", []):
        dfm[row["process"]] = {"violation_count": row["violation_count"], "violations": row["violations"]}
    data["tables"]["dfm"] = dfm
    for proc, d in dfm.items():
        print("== DFM %-18s %d violation(s)" % (proc, d["violation_count"]))
        for v in d["violations"][:20]:
            print("     %-14s %-9s %s" % (v["code"], v["severity"], v["message"]))

    # ---- topology selector -------------------------------------------------
    data["tables"]["selector_drill_hole_faces"] = by_label.get("mcp:aether_query_topology_selector", [{}])[0]
    data["tables"]["health_audit"] = by_label.get("mcp:aether_audit_geometry_health", [{}])[0]

    # ---- parametric sweep --------------------------------------------------
    sw = os.path.join(OUT, "param_sweep.json")
    if os.path.exists(sw):
        sweep = json.load(open(sw, encoding="utf-8"))
        rows = []
        for r in sweep:
            s = r.get("summary")
            if not s:
                rows.append({"param": r["param"], "value": r["value"], "error": r["error"]})
                continue
            last = s["steps"][-1]
            bad = [st for st in s["steps"] if not st["watertight"]]
            rows.append(
                {
                    "param": r["param"],
                    "value": r["value"],
                    "steps": s["step_count"],
                    "volume_mm3": last["vol_mm3"],
                    "watertight": last["watertight"],
                    "non_watertight_steps": len(bad),
                    "faces": last["faces"],
                }
            )
        data["tables"]["param_sweep"] = rows
        print("== parametric sweep:")
        for r in rows:
            print("   ", r)

    with open(os.path.join(OUT, "evidence.json"), "w", encoding="utf-8") as fh:
        json.dump(data, fh, indent=1)
    print("\nwrote exam/out/evidence.json")


def material_block(material, rho, vol, mesh):
    mass = vol * rho
    princ = [p * rho for p in mesh["inertia_principal_mm5"]]
    return {
        "material": material,
        "density_kg_per_mm3": rho,
        "mass_kg": mass,
        "inertia_principal_kg_mm2": princ,
        "inertia_about_centroid_kg_mm2": [[c * rho for c in row] for row in mesh["inertia_about_centroid_mm5"]],
    }


if __name__ == "__main__":
    main()
