#!/usr/bin/env python
"""Drawing + analysis + assembly MCP probes on a given model (both builds)."""
import sys, json, os
sys.path.insert(0, "G:/newcad/target/deep-c/tools")
import dt

OUT = "G:/newcad/target/deep-c/out/mcp"
os.makedirs(OUT, exist_ok=True)


def keys_tree(o, depth=0, maxk=14):
    """Compact description of a JSON value."""
    if isinstance(o, dict):
        return "{" + ", ".join(list(o.keys())[:maxk]) + "}"
    if isinstance(o, list):
        return "[%d]" % len(o)
    if isinstance(o, str):
        return "str(%d):%s" % (len(o), o[:80].replace("\n", " "))
    return repr(o)[:60]


def run(exe, port, label, path):
    src = open(path, encoding="utf-8").read()
    name = os.path.splitext(os.path.basename(path))[0]
    srv = dt.Server(exe, port, label)
    out = {"model": name, "build": label, "steps": []}
    try:
        ev = srv.evaluate_json(src, include_mesh=False)
        summ = dt.summarize(ev)
        last = summ["steps"][-1] if summ["steps"] else None
        out["eval"] = {k: v for k, v in summ.items() if k != "steps"}
        out["last"] = last
        print("[%s] %s eval http=%s vol=%s f=%s" % (label, name, summ["http"],
              last and last["vol"], last and last["faces"]))
        # 1) audit geometry health
        for tool, args in [
            ("aether_audit_geometry_health", {}),
            ("aether_check_dfm_manufacturability", {"process": "Cnc3Axis"}),
            ("aether_check_dfm_manufacturability", {"process": "InjectionMolding"}),
            ("aether_render_section_cut", {}),
            ("aether_evaluate_surface_continuity", {}),
            ("aether_inspect_ast_and_params", {}),
            ("aether_export_manufacturing_bundle", {"part_name": name, "use_ap242": True}),
            ("aether_assemble_kinematic_joint", {"joint_kind": "revolute", "body_name": name}),
            ("aether_simulate_mechanism_motion", {"crank_len_mm": 40.0, "rod_len_mm": 80.0, "steps": 12}),
            ("aether_run_fast_fea_static", {"force_n": 1000.0, "youngs_modulus_mpa": 210000.0,
                                            "yield_strength_mpa": 355.0, "element_size_mm": 5.0}),
            ("aether_render_multiview_vlm_sheet", {}),
            ("aether_measure_spatial_distance", {"point_a": [0, 0, 0], "point_b": [100, 0, 0]}),
            ("aether_search_standard_parts", {"query": "bearing 6202"}),
            ("aether_search_standard_parts", {"query": "RHS 40x40x2"}),
        ]:
            r = srv.mcp(tool, args)
            j = r["json"] or {}
            res = j.get("result") or {}
            rec = {"tool": tool, "args": args, "http": r["http"], "bytes": r["bytes"],
                   "secs": r["secs"], "supported": res.get("supported"),
                   "keys": sorted(res.keys())[:20]}
            # extract a compact payload for the human report
            for k in ("report", "dfm", "audit", "section", "mesh", "bundle", "joint", "motion",
                      "fea", "result", "surface", "params", "bom", "summary"):
                if k in res:
                    rec[k] = res[k]
            txt = ""
            for c in (res.get("content") or []):
                if c.get("type") == "text":
                    txt = c.get("text", "")
            rec["text"] = txt[:1200]
            out["steps"].append(rec)
            print("   mcp %-42s supported=%s %6dB %.2fs %s" % (
                tool, res.get("supported"), r["bytes"], r["secs"], txt[:110].replace("\n", " ")))
        # 2) HLR / drawing exports
        ex = {}
        for kind in ("hlr_svg", "hlr_dxf", "dxf", "stp", "igs", "stl"):
            p = "%s/%s_%s.%s" % (OUT, name, label, kind)
            rr = srv.export(kind, p)
            ex[kind] = rr
            if kind == "hlr_dxf" and rr["bytes"] > 0:
                ex[kind]["dxf"] = dt.dxf_stats(p)
            if kind == "hlr_svg" and rr["bytes"] > 0:
                ex[kind]["svg"] = dt.svg_stats(p)
            if kind == "stp" and rr["bytes"] > 0:
                ex[kind]["step"] = dt.step_stats(p)
            if kind == "stl" and rr["bytes"] > 0:
                ex[kind]["stl"] = dt.stl_metrics(p)
            print("   export %-8s http=%s %8dB" % (kind, rr["http"], rr["bytes"]))
        out["exports"] = ex
    except Exception as e:
        import traceback
        out["exception"] = traceback.format_exc()[-2000:]
        print("EXC", e)
    finally:
        srv.close()
    return out


if __name__ == "__main__":
    models = sys.argv[1:]
    recs = []
    port = 7930
    for path in models:
        recs.append(run(dt.EXE_DEFAULT, port, "default", path))
        port += 1
        recs.append(run(dt.EXE_OCCT, port, "occt", path))
        port += 1
    dt.write_json(OUT + "/mcp_report.json", recs)
    print("wrote", OUT + "/mcp_report.json")
