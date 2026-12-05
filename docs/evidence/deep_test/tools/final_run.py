#!/usr/bin/env python
"""Final deep-test run: scenario matrix (both builds), robustness, performance,
parameter sweep, analysis + exchange-format detail.  Writes out/final/*.json."""
import sys, json, os, math, re, time, zipfile, io, base64
sys.path.insert(0, "G:/newcad/target/deep-c/tools")
import dt

M = "G:/newcad/target/deep-c/models/"
OUT = "G:/newcad/target/deep-c/out/final"
os.makedirs(OUT, exist_ok=True)
os.makedirs(OUT + "/files", exist_ok=True)

BUILDS = [("default", dt.EXE_DEFAULT, 7960), ("occt", dt.EXE_OCCT, 7961)]

SCEN = [
    # (id, name, model, note)
    ("S1",  "machined turned part (stepped shaft)", "s01_shaft.aether"),
    ("S1b", "shaft exact-volume reference", "s01b_shaft_ref.aether"),
    ("S1c", "shaft as single revolve", "s01c_shaft_revolve.aether"),
    ("S2",  "machined prismatic fixture plate (chamfered)", "s02_bracket.aether"),
    ("S2b", "fixture plate no chamfer (exact ref)", "s02b_bracket_nochamfer.aether"),
    ("S3",  "sand casting (draft+R12+cored)", "s03_cast.aether"),
    ("S3b", "casting exact ref (no R12)", "s03b_cast_nofillet.aether"),
    ("S4",  "injection moulded enclosure", "s04_injection.aether"),
    ("S4b", "injection enclosure, 0 deg draft", "s04b_injection_nodraft.aether"),
    ("S5",  "sheet metal bracket", "s05_sheetmetal.aether"),
    ("S6",  "hydraulic manifold", "s06_manifold.aether"),
    ("S6b", "manifold 3 crossing bores (ref)", "s06b_manifold_ref.aether"),
    ("S7",  "semi-open impeller", "s07_impeller.aether"),
    ("S7b", "loft blade attempt", "s07b_loft_blade.aether"),
    ("S7c", "airfoil op probe", "s07c_airfoil_op.aether"),
    ("S8",  "involute-approx spur gear", "s08_gear.aether"),
    ("S8b", "thread probe M8", "s08b_thread.aether"),
    ("S8c", "straight-sided spline", "s08c_spline.aether"),
    ("S9",  "welded portal frame", "s09_frame.aether"),
    ("S9b", "frame + gussets", "s09_frame_gusset.aether"),
    ("S9c", "RHS tube 40x40x2", "s09_tube_rhs.aether"),
    ("S10", "multi-body probe (2 lets)", "s10a_multibody.aether"),
    ("S10b", "disjoint union", "s10b_union_disjoint.aether"),
    ("S10c", "3-part assembly, nominal clearance", "s10c_asm_clearance.aether"),
    ("S10d", "assembly oversize interference", "s10d_asm_interf.aether"),
    ("S16a", "29-step box (response size)", "s16_box29.aether"),
    ("S16b", "50 holes explicit", "s16_plate50.aether"),
    ("S16c", "50 holes linear pattern", "s16_pattern50.aether"),
    ("S16d", "circular pattern count 48", "s16_pattern48_circ.aether"),
    ("S16e", "20 ribs", "s16_ribs20.aether"),
]

EXPORTS = ["stp", "igs", "stl", "dxf", "hlr_svg", "hlr_dxf"]


def export_all(srv, model, build):
    ex = {}
    for kind in EXPORTS:
        p = "%s/files/%s_%s.%s" % (OUT, model, build, kind)
        r = srv.export(kind, p)
        if kind == "stp" and r["bytes"] > 0:
            st = dt.step_stats(p)
            r["step"] = {k: v for k, v in st.items() if k != "names"}
            txt = open(p, "r", errors="replace").read()
            r["step"]["has_PMI"] = bool(re.search(
                r"DIMENSIONAL_(SIZE|LOCATION)|GEOMETRIC_TOLERANCE|SHAPE_(TOLERANCE|ASPECT)|DATUM_FEATURE", txt))
            r["step"]["units_mm"] = "SI_UNIT(.MILLI.,.METRE.)" in txt
            r["step"]["nauo"] = txt.count("NEXT_ASSEMBLY_USAGE_OCCURRENCE")
            r["step"]["product"] = re.search(r"PRODUCT\('([^']*)'", txt).group(1) if "PRODUCT('" in txt else ""
            r["step"]["file_name_hdr"] = re.search(r"FILE_NAME\('([^']*)'", txt).group(1) if "FILE_NAME('" in txt else ""
            r["step"]["timestamp"] = re.search(r"FILE_NAME\('[^']*','?([^',]*)", txt).group(1) if "FILE_NAME('" in txt else ""
            # reference integrity: every #n used must be defined
            defined = set(re.findall(r"#(\d+)\s*=", txt))
            used = set(re.findall(r"#(\d+)", txt))
            r["step"]["dangling_refs"] = len(used - defined)
        elif kind == "igs" and r["bytes"] > 0:
            txt = open(p, "r", errors="replace").read()
            recs = re.findall(r"^\s*(\d{1,3})\s+\d+\s+", txt, re.M)
            types = {}
            for t in recs:
                types[t] = types.get(t, 0) + 1
            r["iges"] = {"records": len(recs), "types": dict(sorted(types.items(), key=lambda kv: -kv[1])[:10]),
                         "start": "S" in txt, "terminate": "T" in txt}
        elif kind == "stl" and r["bytes"] > 0:
            r["stl"] = dt.stl_metrics(p)
        elif kind == "dxf" or kind == "hlr_dxf":
            if r["bytes"] > 0:
                r["dxf"] = dt.dxf_stats(p)
        elif kind == "hlr_svg" and r["bytes"] > 0:
            r["svg"] = dt.svg_stats(p)
        ex[kind] = r
    return ex


def phase_matrix():
    results = []
    for build, exe, port in BUILDS:
        srv = dt.Server(exe, port, build)
        try:
            for sid, name, model in SCEN:
                path = M + model
                src = open(path, encoding="utf-8").read()
                rec = {"id": sid, "name": name, "model": model, "build": build}
                try:
                    t0 = time.time()
                    ev = srv.evaluate_json(src, include_mesh=False)
                    rec["eval"] = dt.summarize(ev)
                    rec["eval_secs"] = round(time.time() - t0, 3)
                    last = rec["eval"]["steps"][-1] if rec["eval"]["steps"] else None
                    rec["final"] = last
                    rec["exports"] = export_all(srv, model, build) if last else {}
                    print("[%s] %-7s %-46s http=%s vol=%s f=%s %s" % (
                        build, sid, name, rec["eval"]["http"],
                        (last or {}).get("vol"), (last or {}).get("faces"),
                        "STP=" + str((rec["exports"].get("stp") or {}).get("step", {}).get("brep_kind"))))
                except Exception as e:
                    import traceback
                    rec["exception"] = traceback.format_exc()[-1500:]
                    print("[%s] %-7s EXC %s" % (build, sid, e))
                results.append(rec)
        finally:
            srv.close()
    dt.write_json(OUT + "/matrix_raw.json", results)


# ---------------------------------------------------------------------------
# robustness / error honesty / state pollution
# ---------------------------------------------------------------------------
BAD = [
    ("empty_source", ""),
    ("whitespace_only", "   \n\t\n"),
    ("garbage", "this is not aether"),
    ("missing_semicolon", "let b = box(dx = 10mm, dy = 10mm, dz = 10mm)"),
    ("unclosed_paren", "let b = box(dx = 10mm, dy = 10mm, dz = 10mm;"),
    ("unknown_op", "let b = box(dx = 10mm, dy = 10mm, dz = 10mm) |> warp(amount = 5mm);"),
    ("bad_unit", "let b = box(dx = 10furlong, dy = 10mm, dz = 10mm);"),
    ("negative_dim", "let b = box(dx = -10mm, dy = 10mm, dz = 10mm);"),
    ("zero_dim", "let b = box(dx = 0mm, dy = 0mm, dz = 0mm);"),
    ("zero_extrude", "let b = extrude(width = 10mm, depth = 10mm, distance = 0mm);"),
    ("huge_dim", "let b = box(dx = 1000000mm, dy = 1000000mm, dz = 1000000mm);"),
    ("tiny_dim", "let b = box(dx = 0.001mm, dy = 0.001mm, dz = 0.001mm);"),
    ("bool_disjoint_intersect", """
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
let b = extrude(width = 10mm, depth = 10mm, distance = 10mm, origin = [50mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
let r = boolean_intersect(base = a, tool = b);
"""),
    ("bool_subtract_identical", """
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
let b = box(dx = 10mm, dy = 10mm, dz = 10mm);
let r = boolean_subtract(base = a, tool = b);
"""),
    ("self_intersect_polygon", """
sketch bowtie {
    point p0 = [0.0, 0.0];
    point p1 = [40.0, 40.0];
    point p2 = [40.0, 0.0];
    point p3 = [0.0, 40.0];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p3);
    line l3(p3, p0);
}
let b = extrude(sketch = bowtie, distance = 10mm, origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
"""),
    ("fillet_too_big", "let b = box(dx = 10mm, dy = 10mm, dz = 10mm) |> fillet(target = edges(convex), radius = 20mm);"),
    ("shell_too_thick", "let b = box(dx = 10mm, dy = 10mm, dz = 10mm) |> shell(open_faces = faces(normal ~ +Z), thickness = 8mm);"),
    ("pattern_negative", "let b = box(dx = 50mm, dy = 50mm, dz = 10mm) |> pattern_circular(count = -3, pcd = 20mm, hole_diam = 4mm, center = [25mm, 25mm, -1mm], depth = 12mm);"),
    ("pattern_huge", "let b = box(dx = 500mm, dy = 500mm, dz = 10mm) |> linear_pattern(count_x = 100000, count_y = 1, spacing_x = 1mm, hole_diam = 1mm, origin = [5mm, 5mm, -1mm], depth = 12mm);"),
    ("duplicate_param", """
@param(group = "G", min = 1mm, max = 100mm) param w = 10.0mm;
@param(group = "G", min = 1mm, max = 100mm) param w = 20.0mm;
let b = box(dx = w, dy = w, dz = w);
"""),
    ("undefined_var", "let b = box(dx = nope, dy = 10mm, dz = 10mm);"),
    ("param_out_of_range", """
@param(group = "G", min = 10mm, max = 100mm) param w = 10.0mm;
let b = box(dx = w, dy = 20mm, dz = 20mm);
"""),
    ("unused_solid_dropped", """
let keep = box(dx = 10mm, dy = 10mm, dz = 10mm);
let drop = box(dx = 20mm, dy = 20mm, dz = 20mm);
"""),
    ("unicode_names", """
@param(group = "Größe", min = 1mm, max = 100mm) param 宽 = 10.0mm;
let 零件 = box(dx = 宽, dy = 20mm, dz = 20mm);
"""),
    ("comments_only", "// nothing here\n/* block */\n"),
]
GOOD = ("good_before", "let b = box(dx = 100mm, dy = 80mm, dz = 50mm);")
GOOD2 = ("good_after", "let b = box(dx = 11mm, dy = 22mm, dz = 33mm);")


def phase_robustness():
    out = {"missing_source_code": None, "invalid_json": None, "cases": [], "pollution": {}}
    srv = dt.Server(dt.EXE_DEFAULT, 7962, "robust")
    try:
        # protocol-level errors
        st, data, _ = srv.req("POST", "/api/evaluate", json.dumps({}).encode())
        out["missing_source_code"] = {"http": st, "body": data[:300].decode("utf-8", "replace")}
        st, data, _ = srv.req("POST", "/api/evaluate", b"{bad json")
        out["invalid_json"] = {"http": st, "body": data[:300].decode("utf-8", "replace")}
        # good baseline, export
        st, data, _ = srv.evaluate(GOOD[1])
        base = json.loads(data)["snapshots"][-1]
        r = srv.export("stp", OUT + "/files/pollution_base.stp")
        out["pollution"]["baseline"] = {"vol": base["volume_after_mm3"], "stp_bytes": r["bytes"],
                                        "stp_sha": r["sha256"]}
        for name, src in BAD:
            rec = {"case": name}
            try:
                st, data, secs = srv.evaluate(src)
                rec["http"] = st
                rec["bytes"] = len(data)
                rec["secs"] = round(secs, 3)
                j = json.loads(data) if data else {}
                ev = j.get("evaluation") or {}
                res = ev.get("result") or {}
                rec["status"] = res.get("status")
                rec["code"] = res.get("code")
                rec["message"] = (res.get("message") or "")[:220]
                snaps = j.get("snapshots") or []
                rec["snapshots"] = len(snaps)
                rec["last_vol"] = snaps[-1]["volume_after_mm3"] if snaps else None
                rec["last_watertight"] = snaps[-1]["is_watertight"] if snaps else None
            except Exception as e:
                rec["exception"] = repr(e)[:300]
            # does the export channel now serve stale/old or new payload?
            try:
                rr = srv.export("stp", OUT + "/files/pollution_%s.stp" % name)
                rec["stp_after"] = {"http": rr["http"], "bytes": rr["bytes"], "sha": rr["sha256"]}
            except Exception as e:
                rec["stp_after"] = {"exception": repr(e)[:200]}
            out["cases"].append(rec)
            print("  %-24s http=%s status=%s snaps=%s vol=%s stp=%s" % (
                name, rec.get("http"), rec.get("status"), rec.get("snapshots"), rec.get("last_vol"),
                rec.get("stp_after", {}).get("bytes")))
        # recovery after failures
        st, data, _ = srv.evaluate(GOOD2[1])
        j = json.loads(data)
        out["recovery"] = {"http": st, "vol": j["snapshots"][-1]["volume_after_mm3"],
                           "status": (j.get("evaluation") or {}).get("result", {}).get("status")}
        # param out of range accepted?
        st, data, _ = srv.evaluate("""
@param(group = "G", min = 10mm, max = 100mm) param w = 10.0mm;
let b = box(dx = w, dy = 20mm, dz = 20mm);
""")
        j = json.loads(data)
        out["param_in_range"] = {"vol": j["snapshots"][-1]["volume_after_mm3"],
                                 "params": j.get("parameters")}
        st, data, _ = srv.evaluate("""
@param(group = "G", min = 10mm, max = 100mm) param w = 900.0mm;
let b = box(dx = w, dy = 20mm, dz = 20mm);
""")
        j = json.loads(data)
        out["param_over_max"] = {"http": st, "vol": j["snapshots"][-1]["volume_after_mm3"],
                                 "status": (j.get("evaluation") or {}).get("result", {}).get("status"),
                                 "params": j.get("parameters")}
    finally:
        srv.close()
    # fresh server: export/MCP before any evaluate
    srv = dt.Server(dt.EXE_DEFAULT, 7963, "fresh")
    try:
        r = srv.export("stp", OUT + "/files/fresh.stp")
        rr = srv.mcp("aether_check_dfm_manufacturability", {"process": "Cnc3Axis"})
        out["export_before_evaluate"] = {"http": r["http"], "bytes": r["bytes"], "head": r["head"][:200]}
        out["mcp_before_evaluate"] = {"http": rr["http"], "supported": ((rr["json"] or {}).get("result") or {}).get("supported"),
                                      "text": [c.get("text") for c in ((rr["json"] or {}).get("result") or {}).get("content", [])][:1]}
    finally:
        srv.close()
    dt.write_json(OUT + "/robustness.json", out)


# ---------------------------------------------------------------------------
# performance / scale
# ---------------------------------------------------------------------------
PERF_MODELS = ["iso_b0_box.aether", "s01_shaft.aether", "s02b_bracket_nochamfer.aether",
               "s16_box29.aether", "s16_plate50.aether", "s16_pattern50.aether",
               "s16_pattern48_circ.aether", "s16_ribs20.aether", "s06_manifold.aether"]
BIG_UNION = "let r = box(dx = 10mm, dy = 10mm, dz = 10mm)" + "".join(
    "\n    |> boolean_union(tool = extrude(width = 10mm, depth = 10mm, distance = 10mm, origin = [%dmm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]))" % (i * 10)
    for i in range(1, 101)) + ";\n"


def phase_perf():
    out = {"models": [], "payload": {}, "repeat": {}, "memory": {}}
    srv = dt.Server(dt.EXE_DEFAULT, 7964, "perf")
    try:
        for m in PERF_MODELS:
            src = open(M + m, encoding="utf-8").read()
            rec = {"model": m}
            t0 = time.time()
            ev = srv.evaluate_json(src, include_mesh=False)
            rec["light_secs"] = round(time.time() - t0, 3)
            rec["light_bytes"] = ev["bytes"]
            s = dt.summarize(ev)
            rec["steps"] = s["step_count"]
            rec["http"] = s["http"]
            rec["vol"] = s["steps"][-1]["vol"] if s["steps"] else None
            rec["error"] = s.get("error")
            # full payload (include_mesh=true) for the smaller ones + one big one
            t0 = time.time()
            evf = srv.evaluate_json(src, include_mesh=True)
            rec["full_secs"] = round(time.time() - t0, 3)
            rec["full_bytes"] = evf["bytes"]
            if m in ("s16_box29.aether",):
                rec["cache_light_secs"] = round(srv.evaluate_json(src, include_mesh=False)["secs"], 3)
            print("  %-32s light=%7dB %.2fs full=%9dB %.2fs steps=%s" % (
                m, rec["light_bytes"], rec["light_secs"], rec["full_bytes"], rec["full_secs"], rec["steps"]))
            out["models"].append(rec)
        # 100-box union
        rec = {"model": "100_box_union"}
        ev = srv.evaluate_json(BIG_UNION, include_mesh=False)
        s = dt.summarize(ev)
        rec.update({"light_bytes": ev["bytes"], "secs": ev["secs"], "steps": s["step_count"],
                    "http": s["http"], "error": s.get("error"),
                    "vol": s["steps"][-1]["vol"] if s["steps"] else None})
        print("  %-32s light=%7dB %.2fs steps=%s vol=%s" % ("100_box_union", rec["light_bytes"],
                                                          rec["secs"], rec["steps"], rec["vol"]))
        out["models"].append(rec)
        # repeated evaluation (cache behaviour + stability)
        src = open(M + "s02b_bracket_nochamfer.aether", encoding="utf-8").read()
        times = []
        for i in range(6):
            t0 = time.time()
            srv.evaluate(src)
            times.append(round(time.time() - t0, 3))
        out["repeat"] = {"model": "s02b_bracket_nochamfer", "times": times}
        # memory (working set of the server process)
        try:
            import subprocess
            r = subprocess.run(["tasklist", "/FI", "PID eq %d" % srv.proc.pid, "/FO", "CSV", "/NH"],
                               capture_output=True, text=True)
            out["memory"]["server_rss_line"] = r.stdout.strip()[:300]
        except Exception as e:
            out["memory"]["error"] = repr(e)
        # long run: 20 more evaluations of a mid-size model, then memory again
        src2 = open(M + "s06_manifold.aether", encoding="utf-8").read()
        t0 = time.time()
        for i in range(5):
            srv.evaluate(src2)
        out["memory"]["5x_manifold_secs"] = round(time.time() - t0, 2)
        try:
            import subprocess
            r = subprocess.run(["tasklist", "/FI", "PID eq %d" % srv.proc.pid, "/FO", "CSV", "/NH"],
                               capture_output=True, text=True)
            out["memory"]["after_5x_rss_line"] = r.stdout.strip()[:300]
        except Exception as e:
            out["memory"]["error2"] = repr(e)
    finally:
        srv.close()
    dt.write_json(OUT + "/perf.json", out)


# ---------------------------------------------------------------------------
# parameter sweep (S14)
# ---------------------------------------------------------------------------
def phase_sweep():
    out = {"runs": []}
    srv = dt.Server(dt.EXE_DEFAULT, 7965, "sweep")
    try:
        base = open(M + "s14_plate.aether", encoding="utf-8").read()
        # 5 L values x 3 T values = 15 runs, W fixed 60, hole 10
        for L in (80.0, 100.0, 120.0, 150.0, 200.0):
            for T in (5.0, 10.0, 20.0):
                src = re.sub(r"param L = [0-9.]+mm;", "param L = %.1fmm;" % L, base)
                src = re.sub(r"param T = [0-9.]+mm;", "param T = %.1fmm;" % T, src)
                ev = srv.evaluate_json(src, include_mesh=False)
                s = dt.summarize(ev)
                vol = s["steps"][-1]["vol"] if s["steps"] else None
                expected = L * 60.0 * T - math.pi * 25.0 * T
                out["runs"].append({"L": L, "T": T, "vol": vol, "expected": expected,
                                    "rel_err": (vol - expected) / expected if vol else None,
                                    "secs": ev["secs"], "bytes": ev["bytes"],
                                    "status": (s.get("error") or {})})
                print("  L=%6.1f T=%5.1f vol=%12.4f exp=%12.4f err=%+0.2e %.3fs %dB" % (
                    L, T, vol, expected, (vol - expected) / expected, ev["secs"], ev["bytes"]))
        # hole diameter sweep
        for d in (5.0, 10.0, 20.0):
            src = re.sub(r"param hole_d = [0-9.]+mm;", "param hole_d = %.1fmm;" % d, base)
            ev = srv.evaluate_json(src, include_mesh=False)
            s = dt.summarize(ev)
            vol = s["steps"][-1]["vol"]
            expected = 100.0 * 60.0 * 10.0 - math.pi * (d / 2) ** 2 * 10.0
            out["runs"].append({"hole_d": d, "vol": vol, "expected": expected,
                                "rel_err": (vol - expected) / expected})
            print("  hole_d=%5.1f vol=%12.4f exp=%12.4f err=%+0.2e" % (d, vol, expected, (vol - expected) / expected))
    finally:
        srv.close()
    dt.write_json(OUT + "/sweep.json", out)


# ---------------------------------------------------------------------------
# analysis (S13): mass properties, inertia, FEA scaling
# ---------------------------------------------------------------------------
def phase_analysis():
    out = {}
    srv = dt.Server(dt.EXE_DEFAULT, 7966, "analysis")
    try:
        src = open(M + "s01b_shaft_ref.aether", encoding="utf-8").read()
        ev = srv.evaluate_json(src, include_mesh=False)
        j = ev["json"]
        snap = j["snapshots"][-1]
        out["snapshot_keys"] = sorted(snap.keys())
        out["mass_property_keys"] = [k for k in snap if any(t in k.lower() for t in
                                                            ("mass", "inertia", "density", "weight", "principal", "gyr"))]
        out["all_metric_fields"] = {k: snap[k] for k in ("volume_after_mm3", "surface_area_mm2",
                                                        "center_of_mass_mm", "bbox_min_mm", "bbox_max_mm",
                                                        "is_watertight") if k in snap}
        # inertia expected for the reference shaft (solid, homogeneous) - not available? compute for report
        # FEA linearity on a simple box
        srv.evaluate(open(M + "iso_b0_box.aether", encoding="utf-8").read())
        fea = []
        for force in (500.0, 1000.0, 2000.0):
            r = srv.mcp("aether_run_fast_fea_static",
                        {"force_n": force, "youngs_modulus_mpa": 210000.0, "yield_strength_mpa": 355.0,
                         "element_size_mm": 5.0})
            jj = (r["json"] or {}).get("result") or {}
            fea.append({"force": force, "disp": jj.get("max_displacement_mm"),
                        "vm": jj.get("max_von_mises_mpa"), "sf": jj.get("min_safety_factor"),
                        "grid": jj.get("voxel_grid"), "pcg": jj.get("pcg_iterations")})
        out["fea_linearity"] = fea
        # analytic cantilever for the bbox 200x150x25
        L, b, h = 200.0, 150.0, 25.0
        I = b * h ** 3 / 12.0
        out["euler_bernoulli_disp_1000N"] = 1000.0 * L ** 3 / (3 * 210000.0 * I)
        # section cut on shaft (already done elsewhere) - repeat key values for the record
        r = srv.mcp("aether_render_section_cut", {"section_z_mm": 60.0})
        out["section_shaft_z60"] = {k: ((r["json"] or {}).get("result") or {}).get(k)
                                    for k in ("area_mm2", "perimeter_mm", "contour_count")}
        # topology optimisation
        r = srv.mcp("aether_optimize_topology_sdf", {"cell_size_mm": 10.0})
        jj = (r["json"] or {}).get("result") or {}
        out["topo"] = {"supported": jj.get("supported"), "keys": sorted(jj.keys()),
                       "text": (jj.get("content") or [{}])[0].get("text", "")[:200]}
        # 3MF validity from the bundle
        r = srv.mcp("aether_export_manufacturing_bundle", {"part_name": "shaft", "use_ap242": True})
        jj = (r["json"] or {}).get("result") or {}
        b64 = (jj.get("bundle") or {}).get("three_mf_base64") or ""
        if b64:
            data = base64.b64decode(b64)
            open(OUT + "/files/shaft.3mf", "wb").write(data)
            try:
                z = zipfile.ZipFile(io.BytesIO(data))
                names = z.namelist()
                model = z.read("3D/3dmodel.model").decode("utf-8", "replace")
                out["3mf"] = {"bytes": len(data), "members": names,
                              "triangles": model.count("<triangle "),
                              "vertices": model.count("<vertex "),
                              "has_xmlns": "schemas.microsoft.com/3dmanufacturing" in model,
                              "head": model[:300]}
            except Exception as e:
                out["3mf"] = {"bytes": len(data), "error": repr(e)}
        # decompile round-trip: features recognised
        r = srv.mcp("aether_decompile_step_to_dsl", {})
        jj = (r["json"] or {}).get("result") or {}
        out["decompile"] = {"supported": jj.get("supported"),
                            "text": (jj.get("content") or [{}])[0].get("text", "")[:400],
                            "keys": sorted(jj.keys())}
        dsl = jj.get("dsl") or jj.get("source") or jj.get("aether_source")
        if dsl:
            open(OUT + "/files/decompiled.aether", "w", encoding="utf-8").write(dsl)
            out["decompile"]["dsl_len"] = len(dsl)
    finally:
        srv.close()
    dt.write_json(OUT + "/analysis.json", out)


if __name__ == "__main__":
    which = sys.argv[1] if len(sys.argv) > 1 else "all"
    if which in ("all", "matrix"):
        phase_matrix()
    if which in ("all", "robust"):
        phase_robustness()
    if which in ("all", "perf"):
        phase_perf()
    if which in ("all", "sweep"):
        phase_sweep()
    if which in ("all", "analysis"):
        phase_analysis()
    print("done", which)
