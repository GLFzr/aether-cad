import json, subprocess, sys, time, urllib.request, urllib.error, socket, os

ROOT = r"G:\newcad"
MODELS = ["probe_fillet", "probe_chamfer", "probe_shell", "probe_cyl_fillet", "probe_draft"]

def wait_port(port, timeout=120):
    t0 = time.time()
    while time.time() - t0 < timeout:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.5): return True
        except OSError: time.sleep(0.3)
    return False

def req(port, method, path, body=b""):
    r = urllib.request.Request(f"http://127.0.0.1:{port}{path}", data=body, method=method,
                               headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(r, timeout=180) as resp: return resp.status, resp.read()
    except urllib.error.HTTPError as e: return e.code, e.read()

def start(cargo_args, port):
    env = dict(os.environ)
    env["TMP"] = os.path.join(ROOT, "target", "tmp"); env["TEMP"] = env["TMP"]
    env["CARGO_TARGET_DIR"] = r"G:/newcad/target/t11-final"
    env["OCCT_ROOT"] = r"G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD"
    p = subprocess.Popen(["cargo","run","-j","1","-q","-p","aether-app"]+cargo_args+["--","--serve",str(port)],
                         cwd=ROOT, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return p

rows=[]
for label, extra, port in [("DEFAULT", [], 7951), ("OCCT", ["--features","occt"], 7952)]:
    proc = start(extra, port)
    try:
        if not wait_port(port):
            print(label, "NO SERVER"); continue
        for m in MODELS:
            src = open(os.path.join(ROOT, "docs", "challenge_exam", "models", m + ".aether"), encoding="utf-8").read()
            st, _ = req(port, "POST", "/api/evaluate", json.dumps({"source_code": src}).encode())
            st2, body2 = req(port, "POST", "/api/export/stp", b"{}")
            t = body2.decode("utf-8","replace")
            rows.append((label, m, st, st2, len(body2),
                         "MANIFOLD" if "MANIFOLD_SOLID_BREP" in t else ("FACETED" if "FACETED_BREP" in t else "OTHER")))
    finally:
        proc.terminate()
        try: proc.wait(timeout=10)
        except Exception: proc.kill()

print(f"{'cfg':8} {'model':18} {'eval':>5} {'stp':>5} {'bytes':>9}  brep")
for r in rows:
    print(f"{r[0]:8} {r[1]:18} {r[2]:5} {r[3]:5} {r[4]:9}  {r[5]}")
