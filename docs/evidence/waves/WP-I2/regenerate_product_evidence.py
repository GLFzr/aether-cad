#!/usr/bin/env python
"""Regenerate the WP-I2 product-surface evidence through the shipped HTTP / MCP entry points.

Run against a live `aether-app --serve <port>` (product default build). It records the branch HEAD
and the binary SHA-256 in the transcript (traced requirement) and verifies the internal reference
closure of the exported AP242 STEP (B1 regression: a `GEOMETRIC_TOLERANCE` that references an
undefined `#id` must fail this check).

Usage:
    python regenerate_product_evidence.py <port> <out_dir> <repo_head> <binary_sha256>
"""

import hashlib
import json
import sys
import urllib.error
import urllib.request

port = int(sys.argv[1])
out_dir = sys.argv[2].rstrip("/")
repo_head = sys.argv[3]
binary_sha = sys.argv[4]
base = "http://127.0.0.1:%d" % port

PMI_SOURCE = """@param(group = "Bore", min = 20mm, max = 30mm)
param bore_d: mm = 24.0mm +-0.021mm;
@datum(letter = "A");
@geometric_tolerance(kind = "FLATNESS", zone = 0.05mm, datum = "A");
let b = box(dx = 100mm, dy = 80mm, dz = 50mm);"""

NARROW_SOURCE = """@param(group = "Bore", min = 1mm, max = 30mm)
param bore_d: mm = 10.0mm +-0.001mm;
let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);"""

DRAW_SOURCE = """@param(group = "Body", min = 80mm, max = 120mm) param L: mm = 100.0mm +-0.02mm;
let b = box(dx = L, dy = 80.0mm, dz = 50.0mm);"""

lines = []


def say(text=""):
    print(text)
    lines.append(text)


def post(path, payload, timeout=240):
    data = json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(base + path, data=data, headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.status, resp.read()
    except urllib.error.HTTPError as err:
        return err.code, err.read()


def evaluate(source):
    status, body = post("/api/evaluate", {"source_code": source})
    return status, json.loads(body.decode("utf-8"))


def mcp(name, arguments):
    status, body = post(
        "/api/mcp",
        {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": arguments}},
    )
    return status, json.loads(body.decode("utf-8"))


def step_entity_graph(stp):
    """Text-level reference closure of the DATA section (definitions vs references)."""
    data = stp[stp.find("DATA;") : stp.rfind("ENDSEC;")]
    defs, refs = set(), set()
    i = 0
    while i < len(data):
        if data[i] != "#":
            i += 1
            continue
        j = i + 1
        while j < len(data) and data[j].isdigit():
            j += 1
        if j == i + 1:
            i += 1
            continue
        ident = int(data[i + 1 : j])
        k = j
        while k < len(data) and data[k] in " \t":
            k += 1
        if k < len(data) and data[k] == "=":
            defs.add(ident)
        else:
            refs.add(ident)
        i = j
    return {"definitions": len(defs), "references": len(refs), "undefined_references": sorted(refs - defs)}


say("== product-surface probe (shipped aether-app --serve, HTTP + /api/mcp only) ==")
say("repo_head=%s" % repo_head)
say("binary_sha256=%s" % binary_sha)
say("kernel=%s" % json.loads(urllib.request.urlopen(base + "/api/health", timeout=10).read())["kernel"])
say()

say("== 1. POST /api/evaluate: tolerance + GD&T model ==")
status, payload = evaluate(PMI_SOURCE)
params = payload.get("parameters") or [{}]
say("http_status=%d snapshots=%d parameters=%s" % (status, len(payload.get("snapshots") or []), [p.get("name") for p in params]))
say("tolerance metadata of the parsed parameter: upper=%s lower=%s" % (params[0].get("tolerance_upper"), params[0].get("tolerance_lower")))
say()

say("== 2. POST /api/export/stp: AP242 PMI entities (B1: graph closure) ==")
status, body = post("/api/export/stp", {})
stp = body.decode("utf-8")
open(out_dir + "/product_pmi_export.stp", "w", encoding="utf-8", newline="\n").write(stp)
say("http_status=%d stp_bytes=%d" % (status, len(stp.encode("utf-8"))))
for entity in ["DIMENSIONAL_SIZE_WITH_PATH", "GEOMETRIC_TOLERANCE", "DATUM_FEATURE", "MANIFOLD_SOLID_BREP", "ADVANCED_FACE", "FACE_SURFACE"]:
    say("entity %-28s count=%d" % (entity, stp.count(entity)))
graph = step_entity_graph(stp)
say("entity_graph=%s" % json.dumps(graph))
say("entity_graph_closed=%s" % (graph["undefined_references"] == []))
for line in stp.splitlines():
    if "DIMENSIONAL_SIZE_WITH_PATH" in line or "GEOMETRIC_TOLERANCE(" in line or "LENGTH_MEASURE_WITH_UNIT(" in line or "DATUM_FEATURE(" in line:
        say("  " + line.strip())
say()

say("== 3. DFM: ±0.001 mm band participates (via /api/mcp) ==")
status, _ = evaluate(NARROW_SOURCE)
status, payload = mcp("aether_check_dfm_manufacturability", {"process": "Cnc3Axis"})
json.dump(payload, open(out_dir + "/product_dfm_payload.json", "w", encoding="utf-8"), ensure_ascii=False, indent=2)
result = payload["result"]
findings = result.get("tolerance_violations") or []
say("http_status=%d supported=%s violation_count=%s tolerance_count=%s tolerance_violations=%d" % (status, result.get("supported"), result.get("violation_count"), result.get("tolerance_count"), len(findings)))
say("tolerance_policy=%s" % json.dumps(result.get("tolerance_policy"), ensure_ascii=False))
for finding in findings:
    say("  %s %s: %s" % (finding.get("code"), finding.get("severity"), finding.get("message")))
say()

say("== 4. drawing DXF: dimension text carries the model tolerance (bundle via /api/mcp) ==")
status, _ = evaluate(DRAW_SOURCE)
status, payload = mcp("aether_export_manufacturing_bundle", {"part_name": "WP-I2-PROBE", "use_ap242": True})
result = payload["result"]
drawing_dxf = result["bundle"].get("drawing_dxf") or ""
open(out_dir + "/product_drawing.dxf", "w", encoding="utf-8", newline="\n").write(drawing_dxf)
drawing = result.get("drawing") or {}
summary = {
    "repo_head": repo_head,
    "binary_sha256": binary_sha,
    "pmi": result.get("pmi"),
    "drawing": {k: v for k, v in drawing.items() if k != "dimensions"},
    "drawing_dimensions": drawing.get("dimensions"),
    "schema": result.get("schema"),
    "bundle_info": result.get("bundle_info"),
}
json.dump(summary, open(out_dir + "/product_bundle_summary.json", "w", encoding="utf-8"), ensure_ascii=False, indent=2)
it = result["bundle"]["stp"].encode("utf-8")
say("http_status=%d pmi_entity_count=%s entities=%s" % (status, (result.get("pmi") or {}).get("entity_count"), (result.get("pmi") or {}).get("entities")))
say("drawing_available=%s dimension_count=%s tolerance_dimension_count=%s" % (drawing.get("available"), drawing.get("dimension_count"), drawing.get("tolerance_dimension_count")))
say("drawing_dimensions=%s" % json.dumps(drawing.get("dimensions"), ensure_ascii=False))
band_text = "100 %%p0.02"
say("drawing_dxf_bytes=%d contains_band(%r)=%s" % (len(drawing_dxf.encode("utf-8")), band_text, band_text in drawing_dxf))
say()

say("== 5. invalid tolerance -> explicit error (task action 3) ==")
digits = "9" * 400
bad_non_finite = '@param(group = "Bore") param bore_d: mm = 24.0mm +-%smm;\nlet b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);' % digits
status, payload = evaluate(bad_non_finite)
say("non_finite_band http_status=%d error=%s" % (status, payload.get("error")))
bad_inverted = '@param(upper_tol = 0.01mm, lower_tol = 0.02mm) param bore_d: mm = 24.0mm;\nlet b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);'
status, payload = evaluate(bad_inverted)
say("upper_below_lower http_status=%d error=%s" % (status, payload.get("error")))
bad_unit = '@param(group = "Bore") param bore_d: mm = 24.0mm +-0.02deg;\nlet b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);'
status, payload = evaluate(bad_unit)
say("unit_mismatch http_status=%d error=%s" % (status, payload.get("error")))
say()

say("== 6. a nominal-only model gets 0 PMI (no fabricated annotation) ==")
status, _ = evaluate("let b = box(dx = 100mm, dy = 80mm, dz = 50mm);")
status, body = post("/api/export/stp", {})
plain = body.decode("utf-8")
plain_pmi = sum(plain.count(entity) for entity in ["DIMENSIONAL_SIZE_WITH_PATH", "GEOMETRIC_TOLERANCE", "DATUM_FEATURE"])
say("http_status=%d stp_bytes=%d pmi_occurrences=%d" % (status, len(plain.encode("utf-8")), plain_pmi))

open(out_dir + "/product_surface_probe.txt", "w", encoding="utf-8", newline="\n").write("\n".join(lines) + "\n")
