"""WP-D1 (M07) after-fix live probe: mass / density / world-origin inertia through the shipped HTTP server.

Runs against `aether-app --serve <port>` built from the fixed branch. Mode selects the acceptance
source:

* ``analytic`` — plain 100x80x50 box in the default (pure-Rust) build: the exact mass must be
  3.14 kg at 7850 kg/m³ and the inertia tensor must be reported as `null` **with a reason**.
* ``occt``     — box + a true 0.001 mm fillet, so the final handle is OCCT-owned: the world-origin
  inertia tensor must be present and match the closed-form box tensor.

Usage: python probe_after_fix.py <analytic|occt> <port> <output_json>
"""

import json
import sys
import urllib.error
import urllib.request

HOST = "http://127.0.0.1"
BOX_SOURCE = "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);"
OCCT_SOURCE = (
    "let body = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n"
    "    |> fillet(target = edges(convex && axis_max(+Z)), radius = 0.001mm);"
)
DENSITY = 7850.0
VOLUME_MM3 = 400_000.0
MASS_KG = 3.14  # 400000 mm^3 * 1e-9 m^3/mm^3 * 7850 kg/m^3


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


def call_tool(port, request_id, name, arguments):
    status, answer = post(
        port,
        "/api/mcp",
        {
            "jsonrpc": "2.0",
            "id": request_id,
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments},
        },
    )
    return status, answer


def rel_error(actual, expected):
    return abs(actual - expected) / abs(expected)


def main():
    try:
        sys.stdout.reconfigure(encoding="utf-8")
    except (AttributeError, ValueError):  # pragma: no cover - console-only nicety
        pass
    mode = sys.argv[1]
    port = int(sys.argv[2])
    output = sys.argv[3]
    source = OCCT_SOURCE if mode == "occt" else BOX_SOURCE
    report = {"probe": f"WP-D1 after fix ({mode} build)", "mode": mode, "port": port}

    status, listing = post(port, "/api/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/list"})
    tools = listing.get("result", {}).get("tools", [])
    names = [tool.get("name") for tool in tools]
    report["tools_list"] = {
        "status": status,
        "tool_count": len(tools),
        "mass_tool_present": "aether_mass_properties" in names,
        "mass_tool_description": next(
            (tool.get("description") for tool in tools if tool.get("name") == "aether_mass_properties"),
            None,
        ),
    }

    # Case A: no material assigned yet. `/api/evaluate` must still ship mass (documented default
    # material), and the snapshot must label that density as an assumption.
    status, evaluation = post(port, "/api/evaluate", {"source_code": source})
    snapshot = (evaluation.get("snapshots") or [{}])[-1]
    report["evaluate_before_assignment"] = {
        "status": status,
        "snapshot_count": len(evaluation.get("snapshots") or []),
        "mass_kg": snapshot.get("mass_kg"),
        "density_kg_m3": snapshot.get("density_kg_m3"),
        "density_source": snapshot.get("density_source"),
        "mass_property_accuracy": snapshot.get("mass_property_accuracy"),
        "inertia_world_origin_kg_m2": snapshot.get("inertia_world_origin_kg_m2"),
        "mass_property_note": snapshot.get("mass_property_note"),
        "control_volume_mm3": snapshot.get("volume_after_mm3"),
        "control_center_of_mass_mm": snapshot.get("center_of_mass_mm"),
    }

    status, applied = call_tool(
        port, 2, "aether_apply_code_patch", {"source_code": source, "density_kg_m3": DENSITY}
    )
    report["apply_code_patch"] = {
        "status": status,
        "jsonrpc_error": (applied.get("error") or {}).get("message"),
        "supported": (applied.get("result") or {}).get("supported"),
    }

    status, evaluation = post(port, "/api/evaluate", {"source_code": source})
    snapshot = (evaluation.get("snapshots") or [{}])[-1]
    report["evaluate"] = {
        "status": status,
        "snapshot_count": len(evaluation.get("snapshots") or []),
        "has_mass_kg": "mass_kg" in snapshot,
        "has_density_kg_m3": "density_kg_m3" in snapshot,
        "has_inertia": "inertia_world_origin_kg_m2" in snapshot,
        "has_mass_property_accuracy": "mass_property_accuracy" in snapshot,
        "mass_kg": snapshot.get("mass_kg"),
        "density_kg_m3": snapshot.get("density_kg_m3"),
        "density_source": snapshot.get("density_source"),
        "inertia_world_origin_kg_m2": snapshot.get("inertia_world_origin_kg_m2"),
        "mass_property_accuracy": snapshot.get("mass_property_accuracy"),
        "mass_property_note": snapshot.get("mass_property_note"),
        "control_volume_mm3": snapshot.get("volume_after_mm3"),
        "control_center_of_mass_mm": snapshot.get("center_of_mass_mm"),
    }
    if isinstance(snapshot.get("mass_kg"), (int, float)):
        report["evaluate"]["mass_rel_error_vs_3p14kg"] = rel_error(snapshot["mass_kg"], MASS_KG)

    status, answer = call_tool(port, 3, "aether_mass_properties", {})
    props = answer.get("result") or {}
    report["mass_tool_call"] = {
        "status": status,
        "jsonrpc_error": (answer.get("error") or {}).get("message"),
        "supported": props.get("supported"),
        "volume_mm3": props.get("volume_mm3"),
        "centroid_mm": props.get("centroid_mm"),
        "density_kg_m3": props.get("density_kg_m3"),
        "density_source": props.get("density_source"),
        "mass_kg": props.get("mass_kg"),
        "inertia_world_origin_kg_m2": props.get("inertia_world_origin_kg_m2"),
        "inertia_unavailable_reason": props.get("inertia_unavailable_reason"),
        "accuracy": props.get("accuracy"),
        "units": props.get("units"),
    }
    if isinstance(props.get("mass_kg"), (int, float)):
        report["mass_tool_call"]["mass_rel_error_vs_3p14kg"] = rel_error(props["mass_kg"], MASS_KG)

    # An explicit, different density must be honoured rather than silently reused.
    status, answer = call_tool(port, 4, "aether_mass_properties", {"density_kg_m3": 2700.0})
    props = answer.get("result") or {}
    report["density_override"] = {
        "status": status,
        "density_kg_m3": props.get("density_kg_m3"),
        "mass_kg": props.get("mass_kg"),
        "expected_mass_kg": VOLUME_MM3 * 1e-9 * 2700.0,
    }

    # A non-physical density must be refused, never used to produce a number.
    status, answer = call_tool(port, 5, "aether_mass_properties", {"density_kg_m3": -5.0})
    props = answer.get("result") or {}
    report["invalid_density"] = {
        "status": status,
        "supported": props.get("supported"),
        "reason": props.get("reason"),
        "has_mass_kg": "mass_kg" in props,
    }

    with open(output, "w", encoding="utf-8") as handle:
        json.dump(report, handle, ensure_ascii=False, indent=2)
    print(json.dumps(report, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
