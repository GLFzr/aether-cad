#!/usr/bin/env python
"""Minimal JSON-RPC-over-stdio driver for `aether-app --mcp-stdio`.

Usage:
  python exam/tools/mcp_run.py <script.json> [out.json]

`script.json` is a list of {"name": <tool>, "arguments": {...}} objects.  Each is
dispatched in order against ONE MCP server process (so workspace state - the
evaluated solid, snapshots, branches - carries across calls, exactly as an MCP
client would experience it).  Results are written to `out.json` and a one-line
summary per call is printed.
"""
import json
import subprocess
import sys
import os

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
EXE = os.path.join(ROOT, "target", "debug", "aether-app.exe")


def main():
    script_path = sys.argv[1]
    out_path = sys.argv[2] if len(sys.argv) > 2 else None
    with open(script_path, "r", encoding="utf-8") as fh:
        calls = json.load(fh)

    env = dict(os.environ)
    env["TMP"] = os.path.join(ROOT, "tmp")
    env["TEMP"] = env["TMP"]
    env["RUST_MIN_STACK"] = "33554432"

    proc = subprocess.Popen(
        [EXE, "--mcp-stdio"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        cwd=ROOT,
        env=env,
        text=True,
        encoding="utf-8",
        bufsize=1,
    )

    results = []

    def rpc(payload):
        proc.stdin.write(json.dumps(payload) + "\n")
        proc.stdin.flush()
        line = proc.stdout.readline()
        if not line:
            err = proc.stderr.read()
            raise RuntimeError("server closed stdout; stderr=%s" % err[-2000:])
        return json.loads(line)

    init = rpc({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {}})
    # Notifications have no id and get no response: write without waiting.
    proc.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
    proc.stdin.flush()
    results.append({"call": "__initialize__", "response": init})
    print("initialize -> ok", flush=True)

    import time
    for idx, call in enumerate(calls, start=1):
        req = {
            "jsonrpc": "2.0",
            "id": idx,
            "method": "tools/call",
            "params": {"name": call["name"], "arguments": call.get("arguments", {})},
        }
        t0 = time.time()
        resp = rpc(req)
        dt = time.time() - t0
        results.append({"call": call, "response": resp})
        # one-line summary
        try:
            res = resp.get("result", {})
            text = ""
            for item in res.get("content", []):
                if item.get("type") == "text":
                    text = item.get("text", "")[:300]
                    break
            print("[%02d] %-42s %7.2fs supported=%s  %s" % (idx, call["name"], dt, res.get("supported"), text), flush=True)
        except Exception as exc:  # pragma: no cover - diagnostics only
            print("[%02d] %s -> %s" % (idx, call["name"], exc))

    proc.stdin.close()
    try:
        proc.wait(timeout=20)
    except subprocess.TimeoutExpired:
        proc.kill()

    if out_path:
        with open(out_path, "w", encoding="utf-8") as fh:
            json.dump(results, fh, indent=1)
        print("wrote", out_path)


if __name__ == "__main__":
    main()
