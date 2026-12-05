#!/usr/bin/env python
"""WP-I10 / M10 evidence probe: capture the shipped product observations the Gate-S
draft cases (docs/evidence/waves/WP-I10/gate_s_case_draft.json) are written against.

Drives ONLY shipped entry points:
  * `aether-app --mcp-stdio` (MCP JSON-RPC)  -> aether_parameter_sweep calls
  * `aether-app --serve <port>` + HTTP       -> POST /api/scan calls

Usage:
    python probe_i10.py --exe target/wt/WP-I10/debug/aether-app.exe \
        --outdir docs/evidence/waves/WP-I10/raw

Writes:
    gate_s_probe_mcp_stdio.json   request/response pairs for every MCP case
    gate_s_probe_scan_http.json   status + body for every HTTP /api/scan case
    gate_s_probe_console.txt      human summary printed by this script
"""

import argparse
import json
import os
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request

MODEL_TWO_PARAMS = (
    '@param(group = "Body", min = 10mm, max = 200mm)\n'
    "param w = 100.0mm;\n"
    '@param(group = "Body", min = 10mm, max = 200mm)\n'
    "param h = 50.0mm;\n"
    "let plate = box(dx = w, dy = 80.0mm, dz = h);"
)
MODEL_ONE_PARAM = (
    '@param(group = "Body", min = 10mm, max = 200mm)\n'
    "param w = 100.0mm;\n"
    "let plate = box(dx = w, dy = 80.0mm, dz = 50.0mm);"
)
# Non-box model (review ④-1): plate with a through hole. Closed-form volume w*60*50 - pi*10^2*50;
# the bbox product is w*60*50, so a bbox-derived number cannot masquerade as a kernel measurement.
MODEL_HOLE = (
    '@param(group = "Body", min = 50mm, max = 150mm)\n'
    "param w = 100.0mm;\n"
    "let plate = box(dx = w, dy = 60.0mm, dz = 50.0mm)\n"
    "    |> drill_hole(center = [50.0mm, 30.0mm, 0.0mm], diameter = 20.0mm, depth = 50.0mm);"
)


def hole_volume(width_mm):
    import math

    return width_mm * 60.0 * 50.0 - math.pi * 10.0 * 10.0 * 50.0


MCP_CASES = [
    (
        "design_table_5_configs",
        {
            "source_code": MODEL_TWO_PARAMS,
            "density_kg_m3": 7850.0,
            "table": [
                {"w": 10.0, "h": 20.0},
                {"w": 20.0, "h": 40.0},
                {"w": 40.0, "h": 60.0},
                {"w": 80.0, "h": 100.0},
                {"w": 160.0, "h": 200.0},
            ],
        },
    ),
    (
        "bad_row_isolated",
        {
            "source_code": MODEL_TWO_PARAMS,
            "table": [
                {"w": 10.0, "h": 20.0},
                {"w": 5.0, "h": 20.0},
                {"w": 40.0, "h": 60.0},
                {"w": 500.0, "h": 60.0},
            ],
        },
    ),
    ("empty_table_refused", {"source_code": MODEL_ONE_PARAM, "table": []}),
    ("unknown_param_refused", {"source_code": MODEL_ONE_PARAM, "table": [{"w": 10.0, "h": 20.0}]}),
    (
        "ranges_cartesian",
        {
            "source_code": MODEL_TWO_PARAMS,
            "ranges": {"w": [10.0, 20.0], "h": {"min": 10.0, "max": 30.0, "steps": 3}},
        },
    ),
    ("fresh_workspace_refusal", {"table": [{"w": 10.0}]}),
    (
        "non_box_hole_measurement",
        {
            "source_code": MODEL_HOLE,
            "density_kg_m3": 7850.0,
            "table": [{"w": 80.0}, {"w": 100.0}, {"w": 120.0}],
        },
    ),
]

HTTP_CASES = [
    ("scan_5_configs", {"source_code": MODEL_TWO_PARAMS, "density_kg_m3": 7850.0,
                        "table": [{"w": 10.0, "h": 20.0}, {"w": 20.0, "h": 40.0},
                                  {"w": 40.0, "h": 60.0}, {"w": 80.0, "h": 100.0},
                                  {"w": 160.0, "h": 200.0}]}, False),
    ("scan_bad_row", {"source_code": MODEL_TWO_PARAMS,
                      "table": [{"w": 10.0, "h": 20.0}, {"w": 5.0, "h": 20.0}]}, False),
    ("scan_non_box_hole", {"source_code": MODEL_HOLE, "density_kg_m3": 7850.0,
                           "table": [{"w": 80.0}, {"w": 100.0}, {"w": 120.0}]}, False),
    ("scan_empty_table", {"source_code": MODEL_ONE_PARAM, "table": []}, False),
    ("scan_unknown_param", {"source_code": MODEL_ONE_PARAM, "table": [{"bogus": 1.0}]}, False),
    ("scan_no_model", {"table": [{"w": 10.0}]}, False),
    ("scan_malformed_json", None, True),
]


def run_mcp_stdio(exe):
    lines = []
    for name, args in MCP_CASES:
        request = {
            "jsonrpc": "2.0",
            "id": name,
            "method": "tools/call",
            "params": {"name": "aether_parameter_sweep", "arguments": args},
        }
        lines.append(json.dumps(request, ensure_ascii=False))
    proc = subprocess.run(
        [exe, "--mcp-stdio"],
        input=("\n".join(lines) + "\n").encode("utf-8"),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=300,
    )
    responses = []
    for raw in proc.stdout.decode("utf-8", "replace").splitlines():
        raw = raw.strip()
        if not raw:
            continue
        try:
            responses.append(json.loads(raw))
        except ValueError:
            responses.append({"unparsed": raw})
    by_id = {}
    for response in responses:
        by_id[str(response.get("id"))] = response
    return {
        "exe": exe,
        "exit_code": proc.returncode,
        "stderr": proc.stderr.decode("utf-8", "replace")[-2000:],
        "requests": [json.loads(line) for line in lines],
        "responses": responses,
        "by_case": {name: by_id.get(name) for name, _ in MCP_CASES},
    }


def free_port(preferred=7987):
    for port in range(preferred, preferred + 40):
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
            try:
                sock.bind(("127.0.0.1", port))
            except OSError:
                continue
            return port
    raise RuntimeError("no free port")


def http_json(port, path, payload, raw_body=None, timeout=120):
    body = raw_body if raw_body is not None else json.dumps(payload).encode("utf-8")
    request = urllib.request.Request(
        "http://127.0.0.1:%d%s" % (port, path),
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status, response.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as error:
        return error.code, error.read().decode("utf-8", "replace")


def http_get(port, path, timeout=10):
    request = urllib.request.Request("http://127.0.0.1:%d%s" % (port, path), method="GET")
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status, response.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as error:
        return error.code, error.read().decode("utf-8", "replace")


def run_http(exe, workdir):
    port = free_port()
    env = dict(os.environ)
    env.setdefault("TMP", os.path.join(workdir, "target", "tmp"))
    env["TEMP"] = env["TMP"]
    proc = subprocess.Popen(
        [exe, "--serve", str(port)],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        cwd=workdir,
        env=env,
    )
    try:
        deadline = time.time() + 60
        while time.time() < deadline:
            try:
                status, _ = http_get(port, "/api/health")
                if status == 200:
                    break
            except Exception:  # noqa: BLE001 - server may not be listening yet
                time.sleep(0.2)
        else:
            raise RuntimeError("aether-app --serve did not answer /api/health in 60s")
        cases = []
        for name, payload, malformed in HTTP_CASES:
            if malformed:
                status, text = http_json(port, "/api/scan", None, raw_body=b"{truncated")
            else:
                status, text = http_json(port, "/api/scan", payload)
            try:
                parsed = json.loads(text)
            except ValueError:
                parsed = None
            cases.append(
                {"case": name, "request": payload, "status": status, "response": parsed,
                 "raw_head": text[:4000] if parsed is None else None}
            )
        return {"exe": exe, "port": port, "cases": cases}
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()


def check_volumes(payload, expected):
    configs = payload.get("configs") or []
    observed = []
    for config in configs:
        if config.get("ok"):
            observed.append(config.get("volume_mm3"))
    return observed, [
        (abs(o - e) / e if e else abs(o - e)) <= 1e-9
        for o, e in zip(observed, expected)
    ]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True)
    parser.add_argument("--outdir", required=True)
    parser.add_argument("--repo", default=os.getcwd())
    args = parser.parse_args()
    os.makedirs(args.outdir, exist_ok=True)
    exe = os.path.abspath(args.exe)
    if not os.path.isfile(exe):
        raise SystemExit("missing aether-app binary: %s" % exe)

    mcp = run_mcp_stdio(exe)
    mcp_path = os.path.join(args.outdir, "gate_s_probe_mcp_stdio.json")
    with open(mcp_path, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(mcp, handle, indent=2, ensure_ascii=False)
        handle.write("\n")

    http = run_http(exe, args.repo)
    http_path = os.path.join(args.outdir, "gate_s_probe_scan_http.json")
    with open(http_path, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(http, handle, indent=2, ensure_ascii=False)
        handle.write("\n")

    lines = ["WP-I10 product probe (shipped aether-app binary)", "exe: %s" % exe, ""]
    lines.append("== MCP tools/call aether_parameter_sweep (--mcp-stdio) ==")
    for name, _ in MCP_CASES:
        response = (mcp.get("by_case") or {}).get(name) or {}
        result = response.get("result") or {}
        error = response.get("error") or {}
        if result:
            lines.append(
                "%-26s result: supported=%s configs=%s ok=%s errors=%s distinct_vol=%s mesh=%s"
                % (
                    name,
                    result.get("supported"),
                    result.get("config_count"),
                    result.get("ok_count"),
                    result.get("error_count"),
                    result.get("distinct_volume_count"),
                    result.get("mesh_included"),
                )
            )
            observed, matches = check_volumes(result, {
                "design_table_5_configs": [16000.0, 64000.0, 192000.0, 640000.0, 2560000.0],
                "bad_row_isolated": [16000.0, 192000.0],
                "ranges_cartesian": [8000.0, 16000.0, 16000.0, 32000.0, 24000.0, 48000.0],
                "non_box_hole_measurement": [hole_volume(80.0), hole_volume(100.0), hole_volume(120.0)],
            }.get(name, []))
            if observed:
                lines.append("    volumes[:%d]=%s closed_form_tol_1e-9=%s"
                             % (len(observed), observed, all(matches)))
            for index, config in enumerate(result.get("configs") or []):
                if config.get("ok") is False:
                    lines.append("    row %s: %s" % (index, config.get("error")))
        else:
            lines.append("%-26s jsonrpc_error: %s" % (name, error.get("message")))
    lines.append("")
    lines.append("== POST /api/scan (--serve) ==")
    for case in http.get("cases") or []:
        response = case.get("response") or {}
        if response:
            summary = "configs=%s ok=%s errors=%s mesh=%s" % (
                response.get("config_count"),
                response.get("ok_count"),
                response.get("error_count"),
                response.get("mesh_included"),
            )
        else:
            summary = "error=%s" % ((case.get("raw_head") or "").strip()[:160],)
        lines.append("%-22s http=%s %s" % (case["case"], case["status"], summary))
    console_path = os.path.join(args.outdir, "gate_s_probe_console.txt")
    with open(console_path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write("\n".join(lines) + "\n")
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
