#!/usr/bin/env python
"""Focused MCP detail dumps for the deep-test report."""
import sys, json, os, base64
sys.path.insert(0, "G:/newcad/target/deep-c/tools")
import dt

OUT = "G:/newcad/target/deep-c/out/mcp"
os.makedirs(OUT, exist_ok=True)

CASES = [
    # (label, model, build, tool, args)
    ("bracket_cnc", "models/s02b_bracket_nochamfer.aether", "default", "aether_check_dfm_manufacturability", {"process": "Cnc3Axis"}),
    ("bracket_inj", "models/s02b_bracket_nochamfer.aether", "default", "aether_check_dfm_manufacturability", {"process": "InjectionMolding"}),
    ("inj_1p5deg", "models/s04_injection.aether", "default", "aether_check_dfm_manufacturability", {"process": "InjectionMolding"}),
    ("inj_0deg", "models/s04b_injection_nodraft.aether", "default", "aether_check_dfm_manufacturability", {"process": "InjectionMolding"}),
    ("manifold_cnc", "models/s06b_manifold_ref.aether", "default", "aether_check_dfm_manufacturability", {"process": "Cnc3Axis"}),
    ("shaft_cnc", "models/s01b_shaft_ref.aether", "default", "aether_check_dfm_manufacturability", {"process": "Cnc3Axis"}),
    ("bundle_bracket", "models/s02b_bracket_nochamfer.aether", "default", "aether_export_manufacturing_bundle", {"part_name": "bracket", "use_ap242": True}),
    ("section_box", "models/iso_b0_box.aether", "default", "aether_render_section_cut", {"section_z_mm": 25.0}),
    ("section_shaft", "models/s01b_shaft_ref.aether", "default", "aether_render_section_cut", {"section_z_mm": 60.0}),
    ("section_inj", "models/s04_injection.aether", "default", "aether_render_section_cut", {"section_z_mm": 5.0}),
    ("multiview", "models/s02b_bracket_nochamfer.aether", "default", "aether_render_multiview_vlm_sheet", {}),
    ("multiview_occt", "models/s02b_bracket_nochamfer.aether", "occt", "aether_render_multiview_vlm_sheet", {}),
    ("assembly", "models/s10c_asm_clearance.aether", "default", "aether_assemble_kinematic_joint", {"joint_kind": "revolute"}),
    ("motion", "models/s10c_asm_clearance.aether", "default", "aether_simulate_mechanism_motion", {"crank_len_mm": 40.0, "rod_len_mm": 80.0, "steps": 12}),
    ("fea", "models/iso_b0_box.aether", "default", "aether_run_fast_fea_static",
     {"force_n": 1000.0, "youngs_modulus_mpa": 210000.0, "yield_strength_mpa": 355.0, "element_size_mm": 5.0}),
    ("fea_fine", "models/iso_b0_box.aether", "default", "aether_run_fast_fea_static",
     {"force_n": 1000.0, "youngs_modulus_mpa": 210000.0, "yield_strength_mpa": 355.0, "element_size_mm": 2.0}),
    ("topo", "models/iso_b0_box.aether", "default", "aether_optimize_topology_sdf", {"cell_size_mm": 10.0}),
    ("stdparts_bearing", None, "default", "aether_search_standard_parts", {"query": "6202"}),
    ("stdparts_rhs", None, "default", "aether_search_standard_parts", {"query": "RHS 40x40x2"}),
    ("stdparts_bolt", None, "default", "aether_search_standard_parts", {"query": "M8 bolt"}),
    ("decompile", "models/s02b_bracket_nochamfer.aether", "default", "aether_decompile_step_to_dsl", {}),
    ("git_commit", "models/iso_b0_box.aether", "default", "aether_git_commit_3d_snapshot", {"branch": "main"}),
    ("heal", "models/iso_b0_box.aether", "default", "aether_trigger_self_healing_loop", {}),
    ("zebra", "models/s08c_spline.aether", "default", "aether_render_zebra_and_curvature", {}),
    ("continuity", "models/s08c_spline.aether", "default", "aether_evaluate_surface_continuity", {}),
]

CACHE = {}

def get_srv(exe, port, label):
    key = (label, port)
    if key not in CACHE:
        CACHE[key] = dt.Server(exe, port, label)
    return CACHE[key]

def main():
    recs = []
    port = 7940
    for label, model, build, tool, args in CASES:
        exe = dt.EXE_DEFAULT if build == "default" else dt.EXE_OCCT
        srv = get_srv(exe, port, build)
        rec = {"label": label, "model": model, "build": build, "tool": tool, "args": args}
        try:
            if model:
                src = open("G:/newcad/target/deep-c/" + model, encoding="utf-8").read()
                ev = srv.evaluate_json(src, include_mesh=False)
                summ = dt.summarize(ev)
                rec["eval_error"] = summ.get("error")
                rec["eval_vol"] = (summ["steps"][-1]["vol"] if summ["steps"] else None)
            r = srv.mcp(tool, args)
            j = r["json"] or {}
            res = j.get("result") or {}
            rec["supported"] = res.get("supported")
            rec["http"] = r["http"]
            rec["bytes"] = r["bytes"]
            # save full result minus giant base64 fields
            trimmed = {}
            for k, v in res.items():
                if isinstance(v, str) and len(v) > 4000:
                    trimmed[k] = {"__truncated_str": len(v), "head": v[:400]}
                else:
                    trimmed[k] = v
            rec["result"] = trimmed
            txt = ""
            for c in (res.get("content") or []):
                if c.get("type") == "text":
                    txt = c.get("text", "")
            rec["text"] = txt[:3000]
            if "png_base64" in trimmed:
                pass
            print("[%-18s] %-40s sup=%-5s %7dB  %s" % (label, tool, res.get("supported"), r["bytes"], txt[:150].replace("\n", " ")))
        except Exception as e:
            import traceback
            rec["exception"] = traceback.format_exc()[-1500:]
            print("[%s] EXC %s" % (label, e))
        recs.append(rec)
    dt.write_json(OUT + "/mcp_detail.json", recs)
    for s in CACHE.values():
        s.close()
    print("wrote", OUT + "/mcp_detail.json")

if __name__ == "__main__":
    main()
