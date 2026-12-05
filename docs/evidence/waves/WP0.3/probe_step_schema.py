#!/usr/bin/env python
"""WP0.3 probe: run one aether-app binary, evaluate a model, export STEP, and report
the *measured* schema and representation entities of the shipped bytes.

Usage: python probe_step_schema.py <binary> <port> <model.aether> [label]

Drives the shipped HTTP/MCP entry points only (same surface Gate-S uses).
"""
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request


def post(url, payload):
    data = json.dumps(payload).encode()
    req = urllib.request.Request(url, data=data, headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=120) as resp:
            return resp.status, resp.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()


def wait_health(port, timeout=60.0):
    deadline = time.time() + timeout
    last = None
    while time.time() < deadline:
        try:
            with urllib.request.urlopen("http://127.0.0.1:%d/api/health" % port, timeout=2) as r:
                if r.status == 200:
                    return True
        except Exception as exc:  # noqa: BLE001
            last = exc
            time.sleep(0.2)
    raise RuntimeError("server did not become healthy: %r" % (last,))


def step_stats(text):
    m = re.search(r"FILE_SCHEMA\s*\(\s*\(\s*'([^']*)'", text)
    return {
        "file_schema": m.group(1) if m else None,
        "ADVANCED_FACE": text.count("ADVANCED_FACE"),
        "FACE_SURFACE": text.count("FACE_SURFACE"),
        "MANIFOLD_SOLID_BREP": text.count("MANIFOLD_SOLID_BREP"),
        "FACETED_BREP": text.count("FACETED_BREP"),
        "CLOSED_SHELL": text.count("CLOSED_SHELL"),
        "bytes": len(text.encode("utf-8")),
    }


def main():
    if len(sys.argv) < 4:
        print(__doc__)
        return 2
    binary, port, model = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    label = sys.argv[4] if len(sys.argv) > 4 else os.path.basename(binary)
    with open(model, "r", encoding="utf-8") as fh:
        source = fh.read()

    log = open(os.path.join(os.environ.get("TMP", "."), "probe_%s.log" % label), "w", encoding="utf-8")
    proc = subprocess.Popen([binary, "--serve", str(port)], stdout=log, stderr=subprocess.STDOUT)
    try:
        wait_health(port)
        out = {"label": label, "binary": binary, "model": os.path.basename(model),
               "binary_sha256": __import__("hashlib").sha256(open(binary, "rb").read()).hexdigest(),
               "binary_bytes": os.path.getsize(binary)}

        status, body = post("http://127.0.0.1:%d/api/evaluate" % port, {"source_code": source})
        ev = json.loads(body)
        out["evaluate_http"] = status
        evaluation = ev.get("evaluation", ev)
        snaps = evaluation.get("snapshots") or []
        out["snapshot_count"] = len(snaps)
        if snaps:
            out["volume_after_mm3"] = snaps[-1].get("volume_after_mm3")
            out["watertight"] = snaps[-1].get("is_watertight")

        status, body = post("http://127.0.0.1:%d/api/export/stp" % port, {"part_name": "ProbePart"})
        out["http_export_stp"] = status
        text = body.decode("utf-8", "replace")
        out["export"] = step_stats(text)
        out["export_volume_line"] = [ln for ln in text.splitlines() if "SI_UNIT" in ln][:1]

        status, body = post("http://127.0.0.1:%d/api/mcp" % port, {
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "aether_export_manufacturing_bundle",
                       "arguments": {"part_name": "ProbePart"}}})
        bundle = json.loads(body)
        result = bundle.get("result") or {}
        out["mcp_http"] = status
        out["bundle_info"] = result.get("bundle_info")
        out["ap242_request_flag"] = result.get("ap242")
        out["reported_schema"] = result.get("schema")
        b = (result.get("bundle") or {}).get("stp")
        if b:
            out["bundle_stp"] = step_stats(b)
        print(json.dumps(out, indent=1, ensure_ascii=False))
        return 0
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()
        log.close()


if __name__ == "__main__":
    sys.exit(main())
