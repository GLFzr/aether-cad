"""WP-D1 (M07) proven-red live probe: the product has no mass-property exit at the baseline.

Runs against the real HTTP server (`aether-app --serve <port>`) built from the unfixed baseline
commit, so the red is a property of the shipped product surface, not of a test harness.

Cases:
  1. MCP `tools/list` — is `aether_mass_properties` advertised at all?
  2. `POST /api/evaluate` on the acceptance box — do the serialized snapshots carry
     `mass_kg` / `density_kg_m3` / `inertia_world_origin_kg_m2` / `mass_property_accuracy`?
  3. MCP `tools/call aether_mass_properties` — explicit JSON-RPC answer.

Usage: python probe_red.py <port> <output_json>
"""

import json
import sys
import urllib.error
import urllib.request

HOST = "http://127.0.0.1"
BOX_SOURCE = "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);"


def post(port, path, payload):
    request = urllib.request.Request(
        f"{HOST}:{port}{path}",
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            return response.status, json.loads(response.read().decode("utf-8"))
    except urllib.error.HTTPError as error:  # non-2xx still carries a JSON body
        return error.code, json.loads(error.read().decode("utf-8"))


def main():
    port = int(sys.argv[1])
    output = sys.argv[2]
    report = {"probe": "WP-D1 baseline red", "port": port}

    status, listing = post(port, "/api/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/list"})
    tools = listing.get("result", {}).get("tools", [])
    names = [tool.get("name") for tool in tools]
    report["tools_list"] = {
        "status": status,
        "tool_count": len(tools),
        "mass_tool_present": "aether_mass_properties" in names,
        "names": names,
    }

    status, evaluation = post(port, "/api/evaluate", {"source_code": BOX_SOURCE})
    snapshot = (evaluation.get("snapshots") or [{}])[0]
    report["evaluate"] = {
        "status": status,
        "snapshot_count": len(evaluation.get("snapshots") or []),
        "snapshot_keys": sorted(snapshot.keys()),
        "has_mass_kg": "mass_kg" in snapshot,
        "has_density_kg_m3": "density_kg_m3" in snapshot,
        "has_inertia": "inertia_world_origin_kg_m2" in snapshot,
        "has_mass_property_accuracy": "mass_property_accuracy" in snapshot,
        "control_volume_after_mm3": snapshot.get("volume_after_mm3"),
        "control_center_of_mass_mm": snapshot.get("center_of_mass_mm"),
    }

    status, answer = post(
        port,
        "/api/mcp",
        {
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": "aether_mass_properties", "arguments": {}},
        },
    )
    report["mass_tool_call"] = {
        "status": status,
        "jsonrpc_error": (answer.get("error") or {}).get("message"),
        "result": answer.get("result"),
    }

    with open(output, "w", encoding="utf-8") as handle:
        json.dump(report, handle, ensure_ascii=False, indent=2)
    print(json.dumps(report, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
