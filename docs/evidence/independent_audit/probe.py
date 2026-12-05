import json, subprocess, sys, time, urllib.request, socket, os

ROOT = r"G:\newcad"

def wait_port(port, timeout=90):
    t0 = time.time()
    while time.time() - t0 < timeout:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.5):
                return True
        except OSError:
            time.sleep(0.3)
    return False

def req(port, method, path, body=b"", ctype="application/json"):
    r = urllib.request.Request(f"http://127.0.0.1:{port}{path}", data=body, method=method,
                               headers={"Content-Type": ctype})
    try:
        with urllib.request.urlopen(r, timeout=120) as resp:
            return resp.status, resp.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()

def run(label, cargo_args, port, source):
    env = dict(os.environ)
    env["TMP"] = os.path.join(ROOT, "target", "tmp"); env["TEMP"] = env["TMP"]
    env["CARGO_TARGET_DIR"] = r"G:/newcad/target/t11-final"
    env["OCCT_ROOT"] = r"G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD"
    proc = subprocess.Popen(["cargo", "run", "-j", "1", "-q", "-p", "aether-app"] + cargo_args + ["--", "--serve", str(port)],
                            cwd=ROOT, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        if not wait_port(port):
            print(label, "SERVER DID NOT START"); return
        ev = req(port, "POST", "/api/evaluate", json.dumps({"source_code": source}).encode())
        print(f"{label}: evaluate -> {ev[0]}  bytes={len(ev[1])}")
        st, body = req(port, "POST", "/api/export/stp", b"{}")
        text = body.decode("utf-8", "replace")
        print(f"{label}: export/stp -> {st} bytes={len(body)} "
              f"MANIFOLD={('MANIFOLD_SOLID_BREP' in text)} FACETED={('FACETED_BREP' in text)}")
        st2, b2 = req(port, "POST", "/api/export/igs", b"{}")
        print(f"{label}: export/igs -> {st2} bytes={len(b2)} head={b2[:120]!r}")
        st3, b3 = req(port, "POST", "/api/export/hlr_svg", b"{}")
        print(f"{label}: export/hlr_svg -> {st3} bytes={len(b3)}")
    finally:
        proc.terminate()
        try: proc.wait(timeout=10)
        except Exception: proc.kill()

src = open(os.path.join(ROOT, r"docs\challenge_exam\models\probe_fillet.aether"), encoding="utf-8").read()
run("DEFAULT", [], 7941, src)
run("OCCT   ", ["--features", "occt"], 7942, src)
