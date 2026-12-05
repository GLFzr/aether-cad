import sys, json, math
sys.path.insert(0, "G:/newcad/target/deep-c/tools")
import dt

srv = dt.Server(dt.EXE_DEFAULT, 7970, "dbg")
try:
    cases = {
      "draft2_rect_200x150x83": "let b = extrude(width = 200.0mm, depth = 150.0mm, distance = 83.0mm, draft = 2.0, origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);",
      "draft0_rect": "let b = extrude(width = 200.0mm, depth = 150.0mm, distance = 83.0mm, draft = 0.0, origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);",
      "draft15_100x100x40": "let b = extrude(width = 100.0mm, depth = 100.0mm, distance = 40.0mm, draft = 1.5, origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);",
    }
    for k, src in cases.items():
        ev = srv.evaluate_json(src, include_mesh=False)
        s = dt.summarize(ev)
        st = s["steps"][-1]
        print(k, "vol", st["vol"], "bbox", st["bbox_min"], st["bbox_max"], "faces", st["faces"])
        # dump faces with plane normals? use raw json
        j = ev["json"]
        snap = j["snapshots"][-1]
        # vertices from mesh
        mesh = snap.get("main_solid_mesh") or {}
        pos = mesh.get("positions") or []
        pts = [tuple(pos[i:i+3]) for i in range(0, len(pos), 3)]
        if pts:
            zs = sorted(set(round(p[2], 6) for p in pts))
            print("   mesh z levels", zs[:8], "nverts", len(pts))
            top = [p for p in pts if abs(p[2]-max(zs))<1e-6]
            bot = [p for p in pts if abs(p[2]-min(zs))<1e-6]
            print("   top x range", round(min(p[0] for p in top),4), round(max(p[0] for p in top),4),
                  "y", round(min(p[1] for p in top),4), round(max(p[1] for p in top),4))
            print("   bot x range", round(min(p[0] for p in bot),4), round(max(p[0] for p in bot),4),
                  "y", round(min(p[1] for p in bot),4), round(max(p[1] for p in bot),4))
    # s03b per-step volumes
    src = open("G:/newcad/target/deep-c/models/s03b_cast_nofillet.aether").read()
    ev = srv.evaluate_json(src, include_mesh=False)
    s = dt.summarize(ev)
    for st in s["steps"]:
        print("  step", st["i"], st["feature"], "op", st["op"], "vol", round(st["vol"],3), "dvol", round(st["dvol"],3))
finally:
    pass
srv.close()
