import json, subprocess, time, urllib.request, urllib.error, socket, os, re
ROOT = r"G:\newcad"
NEW = {
 "hole_then_fillet": """let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = 24.0mm, depth = 50.0mm)
    |> fillet(target = edges(convex), radius = 3.0mm);""",
 "shell_then_fillet": """let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> shell(open_faces = faces(normal ~ +Z), thickness = 3.0mm)
    |> fillet(target = edges(convex), radius = 1.0mm);""",
 "nut_like": """let b = cylinder(radius = 30.0mm, height = 20.0mm, center = [0mm,0mm,0mm], axis = [0mm,0mm,1mm])
    |> drill_hole(center = [0mm,0mm,0mm], diameter = 12.0mm, depth = 20.0mm);""",
}
MODELS = {m: open(os.path.join(ROOT,"docs","challenge_exam","models",m+".aether"),encoding="utf-8").read()
          for m in ["probe_fillet","probe_chamfer","probe_shell","probe_cyl_fillet","probe_draft"]}
MODELS.update(NEW)

def wait(p,t=150):
    t0=time.time()
    while time.time()-t0<t:
        try: socket.create_connection(("127.0.0.1",p),timeout=.5).close(); return True
        except OSError: time.sleep(.3)
    return False
def req(port,path,body=b""):
    r=urllib.request.Request(f"http://127.0.0.1:{port}{path}",data=body,method="POST",headers={"Content-Type":"application/json"})
    try:
        with urllib.request.urlopen(r,timeout=240) as x: return x.status,x.read()
    except urllib.error.HTTPError as e: return e.code,e.read()

def start(extra,port):
    env=dict(os.environ); env["TMP"]=os.path.join(ROOT,"target","tmp"); env["TEMP"]=env["TMP"]
    env["CARGO_TARGET_DIR"]=r"G:/newcad/target/t11-final"
    env["OCCT_ROOT"]=r"G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD"
    return subprocess.Popen(["cargo","run","-j","1","-q","-p","aether-app"]+extra+["--","--serve",str(port)],
        cwd=ROOT,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)

rows=[]
for label, extra, port in [("DEFAULT",[],7971),("OCCT",["--features","occt"],7972)]:
    proc=start(extra,port)
    try:
        if not wait(port): print(label,"no server"); continue
        for m,src in MODELS.items():
            st,b=req(port,"/api/evaluate",json.dumps({"source_code":src}).encode())
            if st!=200:
                rows.append((label,m,"EVAL_%d"%st,"","","","")); continue
            d=json.loads(b); snaps=d["snapshots"]
            last=snaps[-1]
            st2,body2=req(port,"/api/export/stp",b"{}")
            t=body2.decode("utf-8","replace")
            brep = "MANIFOLD" if "MANIFOLD_SOLID_BREP" in t else ("FACETED" if "FACETED_BREP" in t else "OTHER")
            rows.append((label,m,st,round(last["volume_after_mm3"],3),round(last["surface_area_mm2"],2),
                         bool(last.get("healing_warning")),brep,len(body2)))
    finally:
        proc.terminate()
        try: proc.wait(timeout=10)
        except Exception: proc.kill()

print(f"{'cfg':8}{'model':20}{'volume_mm3':>16}{'area_mm2':>12}{'heal':>6}{'brep':>10}{'stp_B':>9}")
for r in rows: print(f"{r[0]:8}{r[1]:20}{str(r[3]):>16}{str(r[4]):>12}{str(r[5]):>6}{r[6]:>10}{str(r[7]):>9}")
