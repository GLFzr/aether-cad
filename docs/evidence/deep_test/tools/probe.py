#!/usr/bin/env python
"""Batch probe: run one or more .aether models through BOTH builds and print
compact lines + write a JSON report.

usage: python probe.py [--no-occt] model1.aether model2.aether ...
"""
import sys, os, json, traceback
sys.path.insert(0, "G:/newcad/target/deep-c/tools")
import dt

OUT = "G:/newcad/target/deep-c/out/probe"
os.makedirs(OUT, exist_ok=True)


def run_model(exe, port, label, path, exports=("stp", "igs", "stl", "dxf", "hlr_svg", "hlr_dxf")):
    src = open(path, "r", encoding="utf-8").read()
    name = os.path.splitext(os.path.basename(path))[0]
    srv = dt.Server(exe, port, label)
    rec = {"model": name, "build": label, "path": path}
    try:
        ev = srv.evaluate_json(src, include_mesh=False)
        rec["eval"] = dt.summarize(ev)
        last = rec["eval"]["steps"][-1] if rec["eval"]["steps"] else None
        if last:
            print("[%-8s] %-26s http=%s steps=%2d vol=%14.4f area=%12.4f wt=%s f=%d e=%d %.2fs %dB"
                  % (label, name, rec["eval"]["http"], rec["eval"]["step_count"], last["vol"] or -1,
                     last["area"] or -1, last["watertight"], last["faces"], last["edges"],
                     rec["eval"]["secs"], rec["eval"]["bytes"]))
        else:
            print("[%-8s] %-26s http=%s err=%s %.2fs %dB" % (label, name, rec["eval"]["http"],
                  json.dumps(rec["eval"].get("error"))[:160], rec["eval"]["secs"], rec["eval"]["bytes"]))
        rec["exports"] = {}
        if last:
            for k in exports:
                p = "%s/%s_%s.%s" % (OUT, name, label, k)
                r = srv.export(k, p)
                rec["exports"][k] = r
                extra = ""
                if k == "stp" and r["http"] == 200 and r["bytes"] > 0:
                    st = dt.step_stats(p)
                    r["step"] = st
                    extra = " %s m=%d f=%d cyl=%d pl=%d bspl=%d schem=%s pc=%d" % (
                        st["brep_kind"], st["MANIFOLD_SOLID_BREP"], st["FACETED_BREP"],
                        st["CYLINDRICAL_SURFACE"], st["PLANE"], st["B_SPLINE_SURFACE"], st["schema"],
                        st["PCURVE_like"])
                elif k == "stl" and r["http"] == 200 and r["bytes"] > 0:
                    sm = dt.stl_metrics(p)
                    r["stl"] = sm
                    extra = " tris=%d vol=%12.3f bnd=%d nonman=%d euler=%d" % (
                        sm["tris"], sm["volume"], sm["boundary_edges"], sm["nonmanifold_edges"], sm["euler_char"])
                elif k == "dxf" and r["bytes"] > 0:
                    ds = dt.dxf_stats(p)
                    r["dxf"] = ds
                    extra = " ents=%s" % json.dumps(ds["entities"])[:120]
                elif k == "hlr_dxf" and r["bytes"] > 0:
                    ds = dt.dxf_stats(p)
                    r["dxf"] = ds
                    extra = " ents=%s" % json.dumps(ds["entities"])[:120]
                elif k == "hlr_svg" and r["bytes"] > 0:
                    ss = dt.svg_stats(p)
                    r["svg"] = ss
                    extra = " lines=%d paths=%d txt=%d" % (ss["lines"], ss["paths"], ss["text"])
                print("    export %-8s http=%s %8dB%s" % (k, r["http"], r["bytes"], extra))
    except Exception as e:
        rec["exception"] = traceback.format_exc()[-2000:]
        print("[%-8s] %-26s EXCEPTION %s" % (label, name, e))
    finally:
        srv.close()
    return rec


def main():
    args = sys.argv[1:]
    do_occt = True
    if args and args[0] == "--no-occt":
        do_occt = False
        args = args[1:]
    if args and args[0] == "--no-export":
        pass
    recs = []
    port = 7901
    for path in args:
        recs.append(run_model(dt.EXE_DEFAULT, port, "default", path))
        port += 1
        if do_occt:
            recs.append(run_model(dt.EXE_OCCT, port, "occt", path))
            port += 1
    out = OUT + "/probe_report.json"
    dt.write_json(out, recs)
    print("wrote", out)


if __name__ == "__main__":
    main()
