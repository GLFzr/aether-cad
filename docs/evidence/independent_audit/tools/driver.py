#!/usr/bin/env python
"""AETHER-CAD independent audit driver (exam-designer, audit-b).

Starts a fresh `aether-app --serve` from an explicitly chosen binary, evaluates a
source file, then runs a list of export / MCP steps against that one session, and
writes every raw response to an output directory.

Usage:
  python driver.py --exe <path> --port 7931 --src model.aether --out out/dir \
                   [--exports stp,stl,hlr_svg,hlr_dxf,dxf] [--mcp calls.json] [--no-mesh]

Only the shipped HTTP product API is used: POST /api/evaluate,
POST /api/export/<kind>, POST /api/mcp.
"""
import argparse
import json
import os
import subprocess
import sys
import time

import urllib.request
import urllib.error


class Server:
    def __init__(self, exe, port):
        self.port = port
        env = dict(os.environ)
        env.setdefault("TMP", r"G:\newcad\target\tmp")
        env.setdefault("TEMP", env["TMP"])
        env["RUST_MIN_STACK"] = "33554432"
        self.proc = subprocess.Popen(
            [exe, "--serve", str(port)],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            cwd=r"G:\newcad",
            env=env,
            text=True,
            encoding="utf-8",
        )
        deadline = time.time() + 60
        while time.time() < deadline:
            if self.proc.poll() is not None:
                err = self.proc.stderr.read()
                raise RuntimeError("server died at startup:\n" + err[-3000:])
            try:
                self.req("GET", "/api/health", b"")
                return
            except Exception:
                time.sleep(0.05)
        raise RuntimeError("server did not come up")

    def req(self, method, path, body=b"", timeout=600):
        url = "http://127.0.0.1:%d%s" % (self.port, path)
        r = urllib.request.Request(url, data=body, method=method)
        if body:
            r.add_header("Content-Type", "application/json")
        with urllib.request.urlopen(r, timeout=timeout) as resp:
            return resp.status, resp.read()

    def close(self):
        self.proc.terminate()
        try:
            self.proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            self.proc.kill()

    def stderr_tail(self):
        try:
            self.proc.terminate()
            out, err = self.proc.communicate(timeout=10)
            return (err or "")[-4000:]
        except Exception:
            return ""


def summarize_eval(ev):
    snaps = ev.get("snapshots", []) or []
    steps = []
    for s in snaps:
        steps.append(
            {
                "i": s.get("step_index"),
                "feature": s.get("feature_name"),
                "op": s.get("op_kind"),
                "vol_before": s.get("volume_before_mm3"),
                "vol_after": s.get("volume_after_mm3"),
                "dvol": s.get("volume_delta_mm3"),
                "area": s.get("surface_area_mm2"),
                "com": s.get("center_of_mass_mm"),
                "bbox": [s.get("bbox_min_mm"), s.get("bbox_max_mm")],
                "watertight": s.get("is_watertight"),
                "nfaces": len(s.get("faces") or []),
                "nedges": len(s.get("edges") or []),
                "ms": s.get("execution_time_ms"),
                "warning": s.get("healing_warning"),
                "mesh_tris": len(((s.get("main_solid_mesh") or {}).get("indices") or [])) // 3,
            }
        )
    evaluation = ev.get("evaluation") or {}
    # The evaluation envelope carries the MCP-style patch result.
    err = None
    res = evaluation.get("result") if isinstance(evaluation, dict) else None
    if isinstance(res, dict):
        err = res.get("error") or (res.get("structuredContent") or {}).get("error")
    return {
        "step_count": len(steps),
        "steps": steps,
        "params": ev.get("parameters"),
        "error": err,
        "raw_eval_keys": sorted(ev.keys()),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    ap.add_argument("--port", type=int, default=7931)
    ap.add_argument("--src", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--exports", default="")
    ap.add_argument("--mcp", default="")
    ap.add_argument("--no-mesh", action="store_true")
    ap.add_argument("--raw", action="store_true", help="save the full /api/evaluate JSON")
    args = ap.parse_args()

    os.makedirs(args.out, exist_ok=True)
    source = open(args.src, "r", encoding="utf-8").read()
    server = Server(args.exe, args.port)
    report = {
        "exe": args.exe,
        "src": args.src,
        "src_sha_len": len(source),
        "evaluate": None,
        "exports": [],
        "mcp": [],
        "server_stderr_tail": "",
    }
    try:
        t0 = time.time()
        body = json.dumps({"source_code": source, "include_mesh": not args.no_mesh}).encode("utf-8")
        st, data = server.req("POST", "/api/evaluate", body)
        dt = (time.time() - t0) * 1000.0
        ev = json.loads(data)
        report["evaluate"] = {"http": st, "wall_ms": dt, "summary": summarize_eval(ev)}
        if args.raw:
            with open(os.path.join(args.out, "evaluate_raw.json"), "w", encoding="utf-8") as fh:
                json.dump(ev, fh)
        summary = report["evaluate"]["summary"]
        print("[evaluate] %d steps, %d ms, error=%s" % (summary["step_count"], dt, summary["error"]))
        for s in summary["steps"]:
            print(
                "  %2d %-28s %-18s V=%14.3f dV=%12.3f wt=%s F=%3d E=%3d %6.1fms%s"
                % (
                    s["i"],
                    str(s["feature"])[:28],
                    str(s["op"]),
                    s["vol_after"] or 0.0,
                    s["dvol"] or 0.0,
                    "T" if s["watertight"] else "F",
                    s["nfaces"],
                    s["nedges"],
                    s["ms"] or 0.0,
                    "  WARN:" + str(s["warning"]) if s["warning"] else "",
                )
            )
        if summary["error"]:
            with open(os.path.join(args.out, "eval_error.json"), "w", encoding="utf-8") as fh:
                json.dump(ev, fh, indent=1)
            print("[evaluate] ERROR payload saved")

        for kind in [k for k in args.exports.split(",") if k]:
            path = os.path.join(args.out, "part_%s.txt" % kind) if kind not in ("stp", "stl", "hlr_svg", "hlr_dxf", "dxf") else os.path.join(args.out, "part." + {"stp": "stp", "stl": "stl", "hlr_svg": "svg", "hlr_dxf": "dxf", "dxf": "dxf"}[kind])
            if kind in ("hlr_dxf",):
                path = os.path.join(args.out, "part_hlr.dxf")
            try:
                st, data = server.req("POST", "/api/export/" + kind, b"{}")
                with open(path, "wb") as fh:
                    fh.write(data)
                report["exports"].append({"kind": kind, "http": st, "bytes": len(data), "path": path})
                print("[export] %-8s http=%d bytes=%d -> %s" % (kind, st, len(data), path))
            except urllib.error.HTTPError as exc:
                data = exc.read()
                report["exports"].append({"kind": kind, "http": -exc.code, "bytes": len(data), "body": data[:800].decode("utf-8", "replace")})
                print("[export] %-8s http=%d ERROR: %s" % (kind, -exc.code, data[:300]))

        if args.mcp:
            calls = json.load(open(args.mcp, "r", encoding="utf-8"))
            for call in calls:
                payload = {
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "tools/call",
                    "params": {"name": call["name"], "arguments": call.get("arguments", {})},
                }
                t0 = time.time()
                st, data = server.req("POST", "/api/mcp", json.dumps(payload).encode("utf-8"))
                dt = (time.time() - t0) * 1000.0
                resp = json.loads(data)
                label = call.get("label") or call["name"]
                with open(os.path.join(args.out, "mcp_%s.json" % label), "w", encoding="utf-8") as fh:
                    json.dump(resp, fh, indent=1)
                report["mcp"].append({"name": call["name"], "label": label, "http": st, "ms": dt, "resp": resp})
                print("[mcp] %-40s %7.1fms -> mcp_%s.json" % (label, dt, label))
    finally:
        report["server_stderr_tail"] = server.stderr_tail()

    with open(os.path.join(args.out, "report.json"), "w", encoding="utf-8") as fh:
        json.dump(report, fh, indent=1)
    print("[done] report ->", os.path.join(args.out, "report.json"))


if __name__ == "__main__":
    main()
