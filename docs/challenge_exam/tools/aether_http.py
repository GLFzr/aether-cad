#!/usr/bin/env python
"""Drive the AETHER-CAD HTTP product API (`aether-app --serve <port>`).

Subcommands:
  evaluate <file.aether> [out.json]   POST /api/evaluate  (snapshots + params)
  export   <kind> <out-path>          POST /api/export/<kind>   (uses the last /api/evaluate state)
  mcp      <tool> <json-args>         POST /api/mcp  -> tools/call
  script   <file.json> [out.json]     run a list of steps against one server process

Steps for `script` are {"op": "evaluate"|"export"|"mcp", ...}; state carries across
them exactly like one workbench session.

This wraps the shipped HTTP server; nothing here is a private kernel shortcut.
"""
import json
import os
import socket
import subprocess
import sys
import time
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
EXE = os.path.join(ROOT, "target", "debug", "aether-app.exe")


class Server:
    def __init__(self, port=7878):
        self.port = port
        env = dict(os.environ)
        env["TMP"] = os.path.join(ROOT, "tmp")
        env["TEMP"] = env["TMP"]
        env["RUST_MIN_STACK"] = "33554432"
        self.proc = subprocess.Popen(
            [EXE, "--serve", str(port)],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            cwd=ROOT,
            env=env,
            text=True,
            encoding="utf-8",
        )
        deadline = time.time() + 30
        while time.time() < deadline:
            try:
                self.req("GET", "/api/health", b"")
                return
            except Exception:
                time.sleep(0.05)
        raise RuntimeError("server did not come up")

    def req(self, method, path, body=b"", ctype="application/json"):
        url = "http://127.0.0.1:%d%s" % (self.port, path)
        r = urllib.request.Request(url, data=body, method=method)
        if body:
            r.add_header("Content-Type", ctype)
        with urllib.request.urlopen(r, timeout=300) as resp:
            return resp.status, resp.read()

    def evaluate(self, source):
        st, data = self.req("POST", "/api/evaluate", json.dumps({"source_code": source}).encode("utf-8"))
        return json.loads(data)

    def export(self, kind, out_path):
        try:
            st, data = self.req("POST", "/api/export/" + kind, b"{}")
        except urllib.error.HTTPError as exc:
            data = exc.read()
            with open(out_path, "wb") as fh:
                fh.write(data)
            return -exc.code
        with open(out_path, "wb") as fh:
            fh.write(data)
        return len(data)

    def mcp(self, name, args=None):
        payload = {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": name, "arguments": args or {}},
        }
        st, data = self.req("POST", "/api/mcp", json.dumps(payload).encode("utf-8"))
        return json.loads(data)

    def close(self):
        self.proc.terminate()
        try:
            self.proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.proc.kill()


def summarize_eval(ev):
    snaps = ev.get("snapshots", [])
    out = {"step_count": len(snaps), "steps": []}
    for s in snaps:
        out["steps"].append(
            {
                "i": s["step_index"],
                "feature": s["feature_name"],
                "op": s["op_kind"],
                "vol_mm3": s["volume_after_mm3"],
                "dvol_mm3": s["volume_delta_mm3"],
                "area_mm2": s["surface_area_mm2"],
                "com_mm": s["center_of_mm"] if "center_of_mm" in s else s.get("center_of_mass_mm"),
                "bbox": [s["bbox_min_mm"], s["bbox_max_mm"]],
                "watertight": s["is_watertight"],
                "faces": len(s.get("faces", [])),
                "edges": len(s.get("edges", [])),
                "tris": len(s.get("main_solid_mesh", {}).get("indices", [])) // 3,
                "healing_warning": s.get("healing_warning"),
            }
        )
    return out


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return
    cmd = sys.argv[1]
    if cmd == "evaluate":
        src = open(sys.argv[2], "r", encoding="utf-8").read()
        srv = Server()
        try:
            ev = srv.evaluate(src)
        finally:
            srv.close()
        summary = summarize_eval(ev)
        print(json.dumps(summary, indent=1))
        if len(sys.argv) > 3:
            with open(sys.argv[3], "w", encoding="utf-8") as fh:
                json.dump(ev, fh)
    elif cmd == "script":
        steps = json.load(open(sys.argv[2], "r", encoding="utf-8"))
        out = []
        srv = Server()
        try:
            for step in steps:
                op = step["op"]
                t0 = time.time()
                if op == "evaluate":
                    src = step.get("source") or open(step["file"], "r", encoding="utf-8").read()
                    ev = srv.evaluate(src)
                    summary = summarize_eval(ev)
                    if isinstance(ev.get("evaluation"), dict) and ev["evaluation"].get("error"):
                        raise SystemExit("[%s] evaluation failed: %s" % (step.get("label", "evaluate"), json.dumps(ev["evaluation"]["error"])))
                    out.append({"step": step.get("label", "evaluate"), "result": summary})
                    print("[%-22s] %6.2fs steps=%d last_vol=%.3f watertight=%s"
                          % (step.get("label", "evaluate"), time.time() - t0, summary["step_count"],
                             summary["steps"][-1]["vol_mm3"] if summary["steps"] else -1,
                             summary["steps"][-1]["watertight"] if summary["steps"] else None), flush=True)
                elif op == "export":
                    n = srv.export(step["kind"], step["out"])
                    out.append({"step": "export:" + step["kind"], "bytes": n, "path": step["out"]})
                    print("[export %-15s] %6.2fs %d bytes -> %s" % (step["kind"], time.time() - t0, n, step["out"]), flush=True)
                elif op == "mcp":
                    res = srv.mcp(step["name"], step.get("arguments"))
                    out.append({"step": "mcp:" + step["name"], "result": res.get("result")})
                    txt = ""
                    r = res.get("result") or {}
                    for c in r.get("content", []):
                        if c.get("type") == "text":
                            txt = c.get("text", "")[:220]
                    print("[mcp %-21s] %6.2fs supported=%s %s" % (step["name"], time.time() - t0, r.get("supported"), txt), flush=True)
                else:
                    raise SystemExit("bad op " + op)
        finally:
            srv.close()
        if len(sys.argv) > 3:
            with open(sys.argv[3], "w", encoding="utf-8") as fh:
                json.dump(out, fh)
            print("wrote", sys.argv[3])
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
