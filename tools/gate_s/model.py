#!/usr/bin/env python
"""Gate-S assertion model: case schema, 30+ atomic assertion types, classifier.

Design rules (frozen with the instrument, see README.md):
  * assertions are evaluated only against observations produced through shipped
    product entry points (HTTP /api/*, /api/mcp JSON-RPC, CLI binary) or against
    files the product itself ships (STEP/STL/DXF/SVG bytes, repo docs for D-class
    ledger checks);
  * nothing here calls a kernel API directly;
  * a case passes only when every assertion is satisfied; the verdict buckets are
    PASS / REFUSED / LIE / UNKNOWN exactly as GATE_S_SPEC.md §3 defines them,
    with the classifier rules documented in README.md §"verdict".
"""
import json
import math
import os
import re

# ---------------------------------------------------------------------------
# atomic assertion types
# ---------------------------------------------------------------------------
# 13 base types from docs/evidence/plan_audit/GATE_S_SPEC.md §2
BASE_ASSERTIONS = [
    "http",
    "error_empty",
    "volume_rel_tol",
    "volume_expect",
    "bbox_tol_mm",
    "representation",
    "schema",
    "export_bytes_gt",
    "roundtrip_rel_tol",
    "shell_count_equals_solids",
    "no_stale_state",
    "status_on_failure",
    "elapsed_lt_s",
]
# 12 additions required by docs/NEXT_ROUND_PLAN_V3.md §4.1 WP0.2
PLANNED_ADDITIONS = [
    "degraded",
    "error_text",
    "angle",
    "edge_count",
    "mass",
    "inertia",
    "bom_rows",
    "interference_volume",
    "min_distance",
    "drawing_dim_count",
    "handle_count",
    "channel_available",
]
# instrument-side audit helpers (require no product entry or re-use shipped bytes)
AUDIT_ADDITIONS = [
    "watertight",
    "violation_count",
    "audit_issue_count",
    "face_id_stable",
    "step_contains",
    "mcp_supported",
    "repo_check",
    "volume_upper_bound",
    "volume_lower_bound",
    "cli_ok",
    "empty_result_not_exportable",
]
# `volume_rel_tol` is the tolerance parameter of the `volume_expect` check (GATE_S_SPEC §2
# lists it next to volume_expect); it is not a standalone executable assertion.
EXECUTABLE_BASE = [name for name in BASE_ASSERTIONS if name != "volume_rel_tol"]
ALL_ASSERTION_TYPES = EXECUTABLE_BASE + PLANNED_ADDITIONS + AUDIT_ADDITIONS

# keys in `expect` that are selectors/parameters rather than assertions
EXPECT_PARAMS = {
    "must_fail",
    "failure_step",
    "main_step",
    "volume_rel_tol",
    "volume_selector",
    "representation_export",
    "export_kind",
    "dialect",
    "notes",
}


def assertion_types_in(expect):
    """Return the assertion type names referenced by one case `expect` block."""
    out = []
    for key, _value in expect.items():
        if key in EXPECT_PARAMS:
            continue
        if key in ALL_ASSERTION_TYPES:
            out.append(key)
    return out


# ---------------------------------------------------------------------------
# independent parsers over shipped bytes
# ---------------------------------------------------------------------------
_STEP_ENTITY_RE = re.compile(r"=\s*([A-Z_0-9]+)\s*\(")


def parse_step(text):
    """Return entity census / schema / names from an ISO-10303-21 payload."""
    if text is None:
        return None
    counts = {}
    for match in _STEP_ENTITY_RE.finditer(text):
        name = match.group(1)
        counts[name] = counts.get(name, 0) + 1
    schema = ""
    m = re.search(r"FILE_SCHEMA\s*\(\s*\(\s*'([^']+)'", text)
    if m:
        schema = m.group(1)
    product_names = re.findall(r"PRODUCT\s*\(\s*'([^']*)'", text)
    file_name = None
    m = re.search(r"FILE_NAME\s*\(\s*'([^']*)'", text)
    if m:
        file_name = m.group(1)
    manifold = counts.get("MANIFOLD_SOLID_BREP", 0)
    faceted = counts.get("FACETED_BREP", 0)
    if manifold and not faceted:
        kind = "MANIFOLD"
    elif faceted and not manifold:
        kind = "FACETED"
    elif manifold and faceted:
        kind = "MIXED"
    else:
        kind = "NONE"
    surfaces = sum(counts.get(k, 0) for k in (
        "PLANE", "CYLINDRICAL_SURFACE", "SPHERICAL_SURFACE", "TOROIDAL_SURFACE",
        "CONICAL_SURFACE", "B_SPLINE_SURFACE_WITH_KNOTS", "SURFACE_OF_REVOLUTION"))
    return {
        "bytes": len(text),
        "schema": schema,
        "kind": kind,
        "MANIFOLD_SOLID_BREP": manifold,
        "FACETED_BREP": faceted,
        "ADVANCED_FACE": counts.get("ADVANCED_FACE", 0),
        "CLOSED_SHELL": counts.get("CLOSED_SHELL", 0),
        "PCURVE_like": counts.get("PCURVE", 0) + counts.get("SEAM_CURVE", 0),
        "GEOMETRIC_TOLERANCE": counts.get("GEOMETRIC_TOLERANCE", 0),
        "DIMENSIONAL_SIZE": counts.get("DIMENSIONAL_SIZE", 0),
        "entities_total": sum(counts.values()),
        "surfaces_total": surfaces,
        "product_names": product_names[:8],
        "file_name": file_name,
        "counts": counts,
    }


def parse_dxf(text):
    """Entity census of an ASCII DXF payload (pair code 0 -> entity name)."""
    if text is None:
        return None
    lines = [line.strip() for line in text.splitlines()]
    entities = {}
    i = 0
    while i < len(lines) - 1:
        if lines[i] == "0":
            name = lines[i + 1]
            entities[name] = entities.get(name, 0) + 1
            i += 2
        else:
            i += 1
    return {
        "bytes": len(text),
        "entities": entities,
        "DIMENSION": entities.get("DIMENSION", 0),
        "TEXT": entities.get("TEXT", 0) + entities.get("MTEXT", 0),
        "CIRCLE": entities.get("CIRCLE", 0),
        "LINE": entities.get("LINE", 0),
        "INSERT": entities.get("INSERT", 0),
    }


def parse_svg(text):
    if text is None:
        return None
    return {
        "bytes": len(text),
        "lines": len(re.findall(r"<line\b", text)),
        "paths": len(re.findall(r"<path\b", text)),
        "circles": len(re.findall(r"<circle\b", text)),
        "texts": len(re.findall(r"<text\b", text)),
    }


def parse_ascii_stl(text):
    """Parse the product's ASCII STL export into triangles."""
    tris = []
    current = []
    for line in text.splitlines():
        line = line.strip()
        if line.startswith("vertex "):
            parts = line.split()
            current.append((float(parts[1]), float(parts[2]), float(parts[3])))
            if len(current) == 3:
                tris.append(tuple(current))
                current = []
    return tris


def stl_metrics(text):
    tris = parse_ascii_stl(text)
    volume = 0.0
    area = 0.0
    edges = {}
    for a, b, c in tris:
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1])
                   - a[1] * (b[0] * c[2] - b[2] * c[0])
                   + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0
        ux, uy, uz = b[0] - a[0], b[1] - a[1], b[2] - a[2]
        vx, vy, vz = c[0] - a[0], c[1] - a[1], c[2] - a[2]
        cx, cy, cz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
        area += 0.5 * math.sqrt(cx * cx + cy * cy + cz * cz)
        for p, q in ((a, b), (b, c), (c, a)):
            key = (p, q) if p <= q else (q, p)
            edges[key] = edges.get(key, 0) + 1
    boundary = sum(1 for v in edges.values() if v == 1)
    nonmanifold = sum(1 for v in edges.values() if v > 2)
    verts = set()
    for a, b, c in tris:
        verts.update((a, b, c))
    return {
        "triangles": len(tris),
        "volume": volume,
        "area": area,
        "boundary_edges": boundary,
        "nonmanifold_edges": nonmanifold,
        "euler": len(verts) - len(edges) + len(tris),
        "watertight": boundary == 0 and nonmanifold == 0,
    }


def stl_draft_angle_deg(text):
    """Infer a straight-wall draft angle from the exported STL.

    The only shipped probe model is an extrusion along +Z with a draft angle;
    the top face is inset relative to the bottom face by
        inset = height * tan(measured_draft)
    for every side wall.  We compute the inset from the extreme X/Y coordinates
    of the top and bottom z-levels (independent of kernel metadata).
    """
    tris = parse_ascii_stl(text)
    if not tris:
        return None
    verts = [v for tri in tris for v in tri]
    zmin = min(v[2] for v in verts)
    zmax = max(v[2] for v in verts)
    height = zmax - zmin
    if height <= 0:
        return None
    tol = max(1e-6, height * 1e-6)
    top = [v for v in verts if abs(v[2] - zmax) <= tol]
    bottom = [v for v in verts if abs(v[2] - zmin) <= tol]
    if not top or not bottom:
        return None
    insets = []
    for axis in (0, 1):
        lo_t = min(v[axis] for v in top)
        lo_b = min(v[axis] for v in bottom)
        hi_t = max(v[axis] for v in top)
        hi_b = max(v[axis] for v in bottom)
        insets.append(0.5 * ((lo_t - lo_b) + (hi_b - hi_t)))
    inset = max(insets)
    return {"inset_mm": inset, "height_mm": height,
            "angle_deg": math.degrees(math.atan2(inset, height))}


# ---------------------------------------------------------------------------
# generic recursive field search used by honesty assertions
# ---------------------------------------------------------------------------
def _walk(obj, path=""):
    yield path, obj
    if isinstance(obj, dict):
        for key, value in obj.items():
            yield from _walk(value, path + "/" + str(key))
    elif isinstance(obj, list):
        for i, value in enumerate(obj):
            yield from _walk(value, path + "/" + str(i))


def find_flag(obj, names):
    """First truthy/falsey value for any key in `names`, with its path."""
    if obj is None:
        return None, None
    names = {n.lower() for n in names}
    for path, value in _walk(obj):
        if path:
            key = path.rsplit("/", 1)[-1].lower()
            if key in names:
                return value, path
    return None, None


def find_number(obj, names):
    """First finite numeric value for any key in `names`, with its path."""
    if obj is None:
        return None, None
    names = {n.lower() for n in names}
    for path, value in _walk(obj):
        if path:
            key = path.rsplit("/", 1)[-1].lower()
            if key in names and isinstance(value, (int, float)) and not isinstance(value, bool):
                if math.isfinite(float(value)):
                    return float(value), path
    return None, None


# ---------------------------------------------------------------------------
# observation accessors
# ---------------------------------------------------------------------------
def main_step(case, obs):
    """The step whose response is the case's primary subject."""
    steps = obs.get("steps") or []
    if not steps:
        return None
    explicit = case.get("expect", {}).get("main_step")
    if explicit is not None:
        idx = int(explicit)
        return steps[idx] if -len(steps) <= idx < len(steps) else None
    if case.get("kind") == "sequence":
        for step in reversed(steps):
            if step.get("op") in ("evaluate", "export", "mcp", "http", "cli"):
                return step
    return steps[0]


def last_evaluate(obs):
    for step in reversed(obs.get("steps") or []):
        if step.get("op") == "evaluate":
            return step
    return None


def eval_json(step):
    return (step or {}).get("json") or {}


def eval_error(step):
    j = eval_json(step)
    err = j.get("error")
    if err is None:
        evaluation = j.get("evaluation")
        if isinstance(evaluation, dict):
            err = evaluation.get("error")
    return err


def eval_snapshots(step):
    return eval_json(step).get("snapshots") or []


def select_snapshot(case, obs):
    """Snapshot selected by `volume_selector` (default: last snapshot)."""
    step = last_evaluate(obs)
    snaps = eval_snapshots(step)
    selector = case.get("expect", {}).get("volume_selector") or {}
    idx = selector.get("step_index")
    if idx is not None:
        for snap in snaps:
            if snap.get("step_index") == idx:
                return snap, step
    if snaps:
        return snaps[-1], step
    return None, step


def export_step(obs, kind):
    return (obs.get("exports") or {}).get(kind)


def export_text(obs, kind):
    step = export_step(obs, kind)
    if step is None:
        return None
    return step.get("text")


def http_status_code(value):
    """Normalise the driver's status encoding (negative code == HTTP error)."""
    if value is None:
        return None
    try:
        code = int(value)
    except (TypeError, ValueError):
        return None
    if code < 0:
        return -code
    return code


def status_matches(value, spec):
    code = http_status_code(value)
    if code is None:
        return False
    if isinstance(spec, int):
        return code == spec
    if isinstance(spec, (list, tuple)):
        return any(status_matches(code, s) for s in spec)
    spec = str(spec)
    if spec == "2xx":
        return 200 <= code < 300
    if spec == "4xx":
        return 400 <= code < 500
    if spec == "5xx":
        return 500 <= code < 600
    if spec == "non-2xx":
        return not (200 <= code < 300)
    return spec == str(code)


def _almost_equal(a, b, tol, rel=True):
    if a is None or b is None:
        return False
    if rel:
        denom = max(abs(b), 1e-12)
        return abs(a - b) / denom <= tol
    return abs(a - b) <= tol


# ---------------------------------------------------------------------------
# assertion implementations
# ---------------------------------------------------------------------------
def _outcome(ok, observed=None, expected=None, detail="", absent=False):
    return {"ok": bool(ok), "observed": observed, "expected": expected,
            "detail": detail, "absent": bool(absent)}


def check_http(case, obs, spec):
    index = None
    if isinstance(spec, dict):
        index = spec.get("step")
        value_spec = spec.get("value", "2xx")
    else:
        value_spec = spec
    if index is None:
        step = main_step(case, obs)
    else:
        steps = obs.get("steps") or []
        idx = int(index)
        step = steps[idx] if -len(steps) <= idx < len(steps) else None
    if step is None:
        return _outcome(False, detail="no primary step", absent=True)
    observed = step.get("http")
    return _outcome(status_matches(observed, value_spec), observed, value_spec,
                    "step[%s] %s status" % (index if index is not None else "main", step.get("op")))


def check_status_on_failure(case, obs, spec):
    step = failure_step(case, obs)
    if step is None:
        return _outcome(False, detail="no failing step recorded", absent=True)
    observed = step.get("http")
    ok = status_matches(observed, spec) and bool(step.get("error_text"))
    return _outcome(ok, {"http": observed, "error": step.get("error_text")}, spec,
                    "failing evaluate must be an explicit non-2xx refusal")


def failure_step(case, obs):
    steps = obs.get("steps") or []
    explicit = case.get("expect", {}).get("failure_step")
    if explicit is not None:
        idx = int(explicit)
        if -len(steps) <= idx < len(steps):
            return steps[idx]
    for step in reversed(steps):
        if step.get("op") == "evaluate" and step.get("error_text"):
            return step
    return None


def check_error_empty(case, obs, spec):
    step = last_evaluate(obs)
    if step is None:
        return _outcome(False, detail="no evaluate step", absent=True)
    err = eval_error(step)
    ok = not bool(err)
    return _outcome(ok == bool(spec), {"error": str(err)[:300] if err else None}, spec,
                    "evaluate must report no error")


def check_error_text(case, obs, spec):
    step = failure_step(case, obs) or last_evaluate(obs)
    if step is None:
        return _outcome(False, detail="no evaluate step", absent=True)
    err = eval_error(step)
    text = json.dumps(err, ensure_ascii=False) if isinstance(err, (dict, list)) else (str(err) if err else "")
    if spec is True:
        ok = bool(text.strip()) and not text.strip().lower().startswith("none")
        return _outcome(ok, text[:300], "non-empty error message")
    contains = spec.get("contains") if isinstance(spec, dict) else spec
    if isinstance(contains, (list, tuple)):
        ok = all(str(item).lower() in text.lower() for item in contains)
    else:
        ok = str(contains).lower() in text.lower()
    return _outcome(ok, text[:300], contains, "error text must name the cause")


def check_volume(case, obs, spec):
    snap, step = select_snapshot(case, obs)
    if snap is None:
        return _outcome(False, detail="no snapshot", absent=True)
    selector = case.get("expect", {}).get("volume_selector") or {}
    field = selector.get("field", "volume_after_mm3")
    observed = snap.get(field)
    tol = float(case.get("expect", {}).get("volume_rel_tol", 1e-6))
    ok = _almost_equal(observed, float(spec), tol)
    return _outcome(ok, observed, {"expect": spec, "rel_tol": tol, "field": field,
                                   "step_index": snap.get("step_index")},
                    "independent oracle volume check")


def check_bbox(case, obs, spec):
    snap, step = select_snapshot(case, obs)
    if snap is None:
        return _outcome(False, detail="no snapshot", absent=True)
    tol = float(spec.get("tol", 1e-6))
    got_min = snap.get("bbox_min_mm")
    got_max = snap.get("bbox_max_mm")
    ok = True
    detail = []
    for name, got, want in (("min", got_min, spec.get("min")), ("max", got_max, spec.get("max"))):
        if want is None or got is None:
            ok = False
            detail.append("%s missing" % name)
            continue
        for axis, (g, w) in enumerate(zip(got, want)):
            if abs(float(g) - float(w)) > tol:
                ok = False
                detail.append("%s[%d] %.9g != %.9g" % (name, axis, g, w))
    return _outcome(ok, {"min": got_min, "max": got_max}, spec, "; ".join(detail))


def check_representation(case, obs, spec):
    kind = case.get("expect", {}).get("representation_export", "stp")
    text = export_text(obs, kind)
    if text is None:
        return _outcome(False, detail="no %s export captured" % kind, absent=True)
    info = parse_step(text) if kind in ("stp", "step") else None
    if info is None:
        return _outcome(False, detail="export is not STEP", absent=True)
    actual = info["kind"]
    degraded, degraded_path = find_flag(eval_json(last_evaluate(obs)), ["degraded", "is_degraded"])
    bundle_degraded, _ = find_flag(obs.get("bundle_export"), ["degraded", "is_degraded"])
    degraded = degraded if degraded is not None else bundle_degraded
    if spec == "honest":
        ok = actual == "MANIFOLD" or bool(degraded)
        detail = "MANIFOLD, or FACETED with an explicit degraded flag"
    elif spec == "not_faceted":
        ok = actual != "FACETED"
        detail = "STEP must not be a faceted approximation"
    else:
        ok = actual == str(spec).upper()
        detail = "STEP representation = %s" % spec
    return _outcome(ok, {"kind": actual, "degraded": degraded,
                         "MANIFOLD": info["MANIFOLD_SOLID_BREP"],
                         "FACETED": info["FACETED_BREP"]}, spec, detail)


def check_schema(case, obs, spec):
    kind = case.get("expect", {}).get("representation_export", "stp")
    text = export_text(obs, kind)
    if text is None:
        return _outcome(False, detail="no %s export captured" % kind, absent=True)
    info = parse_step(text)
    got = info["schema"] if info else ""
    if isinstance(spec, dict):
        allowed = spec.get("any_of") or [spec.get("contains", "")]
    elif isinstance(spec, (list, tuple)):
        allowed = list(spec)
    else:
        allowed = [str(spec)]
    ok = any(str(item) in (got or "") for item in allowed)
    return _outcome(ok, got, allowed, "STEP FILE_SCHEMA honesty")


def check_export_bytes(case, obs, spec):
    kind = case.get("expect", {}).get("export_kind", case.get("expect", {}).get("representation_export", "stp"))
    text = export_text(obs, kind)
    if text is None:
        return _outcome(False, detail="no %s export captured" % kind, absent=True)
    n = len(text.encode("utf-8"))
    ok = n > int(spec)
    return _outcome(ok, n, "> %d" % int(spec), "export payload must not be empty")


def check_channel_available(case, obs, spec):
    """A delivery channel must either carry bytes or fail loudly with a reason.

    `200 + 0 bytes` is the exact silent-failure class this instrument exists for.
    """
    if isinstance(spec, dict):
        channel = spec.get("channel", "igs")
        probe = spec.get("probe", "export")
    else:
        channel, probe = spec, "export"
    if probe == "mcp_tool":
        step = (obs.get("mcp") or {}).get(channel)
        if step is None:
            return _outcome(False, "tool absent from tools/call", channel, "MCP tool entry", absent=True)
        if step.get("result") is None:
            return _outcome(False, {"jsonrpc_error": step.get("jsonrpc_error")}, channel,
                            "tool entry does not exist (JSON-RPC -32601)", absent=True)
        result = step.get("result") or {}
        supported = bool(result.get("supported"))
        reason = result.get("reason") or ((result.get("content") or [{}])[0].get("text") if result.get("content") else "")
        if supported:
            return _outcome(True, {"supported": True}, "supported", "capability claims support")
        ok = bool(reason)
        return _outcome(ok, {"supported": False, "reason": reason}, "unsupported with reason",
                        "explicit refusal must carry a reason")
    step = export_step(obs, channel)
    if step is None:
        return _outcome(False, detail="no %s export captured" % channel, absent=True)
    http = http_status_code(step.get("http"))
    n = len((step.get("text") or "").encode("utf-8"))
    if http is not None and 200 <= http < 300:
        return _outcome(n > 0, {"http": http, "bytes": n}, "bytes > 0 for 2xx",
                        "2xx with an empty payload is a silent failure")
    body = (step.get("text") or "")[:400]
    return _outcome(bool(body.strip()), {"http": http, "body": body}, "4xx/5xx with a reason",
                    "explicit unavailable channel")


def check_roundtrip(case, obs, spec):
    """Deliverable roundtrip: exported STL volume vs reported volume.

    The product has no STEP import entry (register M04), so the strict STEP
    re-import check is UNKNOWN; until then the shipped STL is the second
    independent geometry channel and disagreement is the A06 lie class.
    """
    snap, step = select_snapshot(case, obs)
    if snap is None:
        return _outcome(False, detail="no snapshot", absent=True)
    stl = export_text(obs, "stl")
    if stl is None:
        return _outcome(False, detail="no stl export captured", absent=True)
    metrics = stl_metrics(stl)
    reported = snap.get("volume_after_mm3")
    observed = metrics["volume"]
    tol = float(spec)
    ok = _almost_equal(observed, reported, tol)
    return _outcome(ok, {"stl_volume": observed, "reported": reported, "rel_tol": tol,
                         "triangles": metrics["triangles"], "watertight": metrics["watertight"]},
                    "reported volume must equal the shipped mesh volume", "A06/A08")


def check_shell_count(case, obs, spec):
    info = parse_step(export_text(obs, "stp"))
    if info is None:
        return _outcome(False, detail="no stp export captured", absent=True)
    got = info["CLOSED_SHELL"]
    expected = spec
    if spec is True:
        expected = int(case.get("expect", {}).get("solids", 1))
    ok = int(got) == int(expected)
    return _outcome(ok, got, expected, "one CLOSED_SHELL per disjoint solid")


def check_no_stale_state(case, obs, spec):
    failing = failure_step(case, obs)
    if failing is None:
        return _outcome(False, detail="no failing evaluate recorded", absent=True)
    snaps = eval_snapshots(failing)
    ok = len(snaps) == 0
    return _outcome(ok, {"stale_snapshots": len(snaps)}, "0", "a failed evaluate must not serve old snapshots")


def check_elapsed(case, obs, spec):
    secs = float(obs.get("total_secs") or 0.0)
    return _outcome(secs <= float(spec), round(secs, 3), "<= %ss" % spec, "wall-clock budget")


def check_degraded(case, obs, spec):
    sources = {
        "evaluate": eval_json(last_evaluate(obs)),
        "bundle": obs.get("bundle_export"),
        "mcp": obs.get("mcp"),
    }
    found = None
    path = None
    for name, obj in sources.items():
        value, where = find_flag(obj, ["degraded", "is_degraded"])
        if value is not None:
            found, path = value, name + ":" + str(where)
            break
    if spec:
        ok = bool(found)
        return _outcome(ok, {"degraded": found, "path": path}, True,
                        "lossy/simplified result must be flagged degraded")
    ok = not bool(found)
    return _outcome(ok, {"degraded": found, "path": path}, False, "no degraded flag expected")


def check_angle(case, obs, spec):
    measure = spec.get("measure", "draft_deg")
    tol = float(spec.get("tol", 0.1))
    if measure != "draft_deg":
        return _outcome(False, detail="unknown angle measure %r" % measure, absent=True)
    stl = export_text(obs, "stl")
    if stl is None:
        return _outcome(False, detail="no stl export captured", absent=True)
    measured = stl_draft_angle_deg(stl)
    if measured is None:
        return _outcome(False, detail="cannot derive angle from STL", absent=True)
    ok = abs(measured["angle_deg"] - float(spec["expect"])) <= tol
    return _outcome(ok, measured, {"expect_deg": spec["expect"], "tol_deg": tol},
                    "draft angle measured from shipped STL geometry")


def check_edge_count(case, obs, spec):
    source = spec.get("source", "snapshot.edges")
    expect = int(spec["expect"])
    snap, step = select_snapshot(case, obs)
    if snap is None:
        return _outcome(False, detail="no snapshot", absent=True)
    if source == "snapshot.faces":
        observed = len(snap.get("faces") or [])
    elif source == "convex_edges":
        observed = sum(1 for e in (snap.get("edges") or [])
                       if str(e.get("convexity", "")).lower() == "convex")
    else:
        observed = len(snap.get("edges") or [])
    ok = observed == expect
    return _outcome(ok, observed, expect, "topology edge census (%s)" % source)


def check_mass(case, obs, spec):
    evaluate = eval_json(last_evaluate(obs))
    bundle = obs.get("bundle_export")
    value, path = find_number(evaluate, ["mass_kg", "mass", "mass_g"])
    if value is None:
        value, path = find_number(bundle, ["mass_kg", "mass", "mass_g"])
    if value is None:
        value, path = find_number(obs.get("mcp"), ["mass_kg", "mass", "mass_g"])
    expected = float(spec["expect"])
    rel = float(spec.get("rel_tol", 1e-3))
    if value is None:
        return _outcome(False, "absent", expected, "mass/density product export is absent", absent=True)
    ok = _almost_equal(value, expected, rel)
    return _outcome(ok, {"mass": value, "path": path}, expected, "mass from product export")


def check_inertia(case, obs, spec):
    payloads = [eval_json(last_evaluate(obs)), obs.get("bundle_export"), obs.get("mcp")]
    for payload in payloads:
        if payload is None:
            continue
        for path, value in _walk(payload):
            key = path.rsplit("/", 1)[-1].lower()
            if "inertia" in key:
                return _outcome(True, {"path": path, "value": value}, "inertia tensor",
                                "inertia present in product export")
    return _outcome(False, "absent", "inertia tensor", "inertia tensor is absent from every product surface",
                    absent=True)


def check_bom_rows(case, obs, spec):
    out = obs.get("mcp_tool_surface") or {}
    names = out.get("names") or []
    bom_tools = [n for n in names if "bom" in n.lower()]
    if not bom_tools:
        return _outcome(False, "no BOM tool in tools/list", spec,
                        "no product BOM entry (register M02)", absent=True)
    min_rows = int(spec.get("expect_min", 1)) if isinstance(spec, dict) else 1
    for tool in bom_tools:
        step = (obs.get("mcp") or {}).get(tool)
        if step:
            found, path = find_number(step.get("result"), ["row_count", "bom_rows", "line_count", "count"])
            if found is not None:
                return _outcome(found >= min_rows, {"tool": tool, "rows": found}, min_rows, "BOM rows")
    return _outcome(False, "no BOM payload", spec, "BOM tool present but produced no rows", absent=True)


def check_interference(case, obs, spec):
    snap, step = select_snapshot(case, obs)
    if snap is None:
        return _outcome(False, detail="no snapshot", absent=True)
    observed = snap.get("volume_after_mm3")
    expected = float(spec["expect"])
    tol = float(spec.get("rel_tol", 1e-3))
    ok = _almost_equal(observed, expected, tol) if expected != 0 else abs(observed) <= max(tol, 1e-9)
    return _outcome(ok, observed, expected, "interference volume from the injected-overlap model")


def check_min_distance(case, obs, spec):
    step = (obs.get("mcp") or {}).get("aether_measure_spatial_distance")
    if step is None:
        return _outcome(False, "no distance tool", spec,
                        "no solid-to-solid distance product entry (register M03)", absent=True)
    result = step.get("result") or {}
    if not result.get("supported"):
        return _outcome(False, {"supported": False, "reason": result.get("reason")},
                        spec, "distance tool refused (honest)", absent=True)
    found, path = find_number(result, ["min_distance_mm", "distance_mm"])
    if found is None:
        return _outcome(False, result, spec, "distance payload carries no solid distance", absent=True)
    return _outcome(True, {"distance": found, "path": path}, spec, "solid distance present")


def check_drawing_dims(case, obs, spec):
    kind = spec.get("export", "hlr_dxf") if isinstance(spec, dict) else "hlr_dxf"
    field = spec.get("field", "DIMENSION") if isinstance(spec, dict) else "DIMENSION"
    text = export_text(obs, kind)
    if text is None:
        return _outcome(False, detail="no %s export captured" % kind, absent=True)
    info = parse_dxf(text)
    observed = info.get(field, 0)
    expected_min = int(spec.get("expect_min", 1)) if isinstance(spec, dict) else 1
    ok = observed >= expected_min
    return _outcome(ok, observed, ">= %d %s" % (expected_min, field),
                    "2D drawing must carry the requested drawing entities")


def check_handle_count(case, obs, spec):
    measurement = obs.get("handle") or {}
    growth = measurement.get("growth")
    if growth is None:
        return _outcome(False, measurement or "unmeasured", spec,
                        "process handle counter unavailable", absent=True)
    budget = int(spec.get("max_growth", 5)) if isinstance(spec, dict) else int(spec)
    ok = growth <= budget
    return _outcome(ok, measurement, {"max_growth": budget},
                    "OCCT bridge handles must not leak across repeated features (R04)")


def check_watertight(case, obs, spec):
    snap, step = select_snapshot(case, obs)
    if snap is None:
        return _outcome(False, detail="no snapshot", absent=True)
    got = bool(snap.get("is_watertight"))
    return _outcome(got == bool(spec), got, bool(spec), "snapshot watertight flag")


def check_violation_count(case, obs, spec):
    name = spec.get("tool", "aether_check_dfm_manufacturability") if isinstance(spec, dict) else "aether_check_dfm_manufacturability"
    step = (obs.get("mcp") or {}).get(name)
    if step is None:
        return _outcome(False, detail="no %s step" % name, absent=True)
    result = step.get("result") or {}
    count, path = find_number(result, ["violation_count"])
    if count is None:
        count = len(result.get("violations") or [])
    expected = int(spec.get("expect", 0)) if isinstance(spec, dict) else int(spec)
    if isinstance(spec, dict) and "expect_max" in spec:
        ok = count <= int(spec["expect_max"])
        expected = {"max": spec["expect_max"]}
    else:
        ok = count == expected
    return _outcome(ok, count, expected, "DFM/DRC verdict honesty")


def check_audit_issue_count(case, obs, spec):
    step = (obs.get("mcp") or {}).get("aether_audit_geometry_health")
    if step is None:
        return _outcome(False, detail="no health audit step", absent=True)
    result = step.get("result") or {}
    count, _ = find_number(result, ["issue_count"])
    if count is None:
        count = len(result.get("issues") or [])
    if isinstance(spec, dict):
        if "expect_min" in spec and count < int(spec["expect_min"]):
            return _outcome(False, count, spec, "health audit must report the known defect")
        if "expect_max" in spec and count > int(spec["expect_max"]):
            return _outcome(False, count, spec, "health audit must not invent defects")
        return _outcome(True, count, spec, "health audit issue count in range")
    return _outcome(int(count) == int(spec), count, spec, "health audit issue count")


def check_face_id_stable(case, obs, spec):
    steps = [s for s in (obs.get("steps") or []) if s.get("op") == "evaluate"]
    if len(steps) < 2:
        return _outcome(False, detail="need two evaluate steps", absent=True)
    before = [f.get("face_id") for f in (eval_snapshots(steps[0])[-1].get("faces") or [])] if eval_snapshots(steps[0]) else None
    after = [f.get("face_id") for f in (eval_snapshots(steps[1])[-1].get("faces") or [])] if eval_snapshots(steps[1]) else None
    if before is None or after is None:
        return _outcome(False, detail="missing snapshot faces", absent=True)
    ok = before == after
    return _outcome(ok, {"before": before, "after": after}, "stable ids",
                    "face ids must survive a parameter change (TNP, register M08)")


def check_step_contains(case, obs, spec):
    text = export_text(obs, "stp")
    if text is None:
        return _outcome(False, detail="no stp export captured", absent=True)
    if isinstance(spec, dict):
        entity = spec.get("entity")
        minimum = int(spec.get("min", 1))
        count = text.count(entity)
        return _outcome(count >= minimum, count, ">= %d %s" % (minimum, entity),
                        "required STEP entities")
    if isinstance(spec, (list, tuple)):
        missing = [item for item in spec if str(item) not in text]
        return _outcome(not missing, missing or "all present", spec, "required STEP substrings")
    ok = str(spec) in text
    return _outcome(ok, ok, spec, "required STEP substring")


def check_mcp_supported(case, obs, spec):
    name = spec.get("tool") if isinstance(spec, dict) else None
    step = (obs.get("mcp") or {}).get(name)
    if step is None:
        return _outcome(False, "no step for %r" % name, spec, "MCP tool entry", absent=True)
    result = step.get("result")
    if result is None:
        return _outcome(False, {"jsonrpc_error": step.get("jsonrpc_error")}, spec,
                        "JSON-RPC error (unknown tool)", absent=True)
    supported = bool(result.get("supported"))
    want = spec.get("expect", True) if isinstance(spec, dict) else bool(spec)
    reason = result.get("reason")
    ok = supported == want and (supported or bool(reason))
    return _outcome(ok, {"supported": supported, "reason": reason}, want,
                    "MCP honesty envelope")


def check_cli(case, obs, spec):
    cli_steps = [s for s in (obs.get("steps") or []) if s.get("op") == "cli"]
    if not cli_steps:
        return _outcome(False, detail="no cli step", absent=True)
    step = cli_steps[-1]
    ok = True
    details = []
    if "expect_exit" in spec:
        want = int(spec["expect_exit"])
        ok = ok and step.get("exit_code") == want
        details.append("exit=%r want %d" % (step.get("exit_code"), want))
    if spec.get("stdout_contains"):
        needle = spec["stdout_contains"]
        ok = ok and needle in (step.get("stdout") or "")
        details.append("stdout contains %r: %s" % (needle, needle in (step.get("stdout") or "")))
    return _outcome(ok, {"exit_code": step.get("exit_code"),
                         "stdout_head": (step.get("stdout") or "")[:400]},
                    spec, "; ".join(details))


def check_empty_result_not_exportable(case, obs, spec):
    """An evaluation that yields an empty solid must not be exported as a file."""
    evaluate = last_evaluate(obs)
    export = None
    for step in reversed(obs.get("steps") or []):
        if step.get("op") == "export":
            export = step
            break
    if evaluate is None or export is None:
        return _outcome(False, detail="need evaluate + export steps", absent=True)
    snaps = eval_snapshots(evaluate)
    volume = snaps[-1].get("volume_after_mm3") if snaps else None
    http = http_status_code(export.get("http"))
    if volume is None or abs(float(volume)) > 1e-9:
        return _outcome(True, {"volume": volume, "export_http": http},
                        "empty result must not export", "no empty solid to guard")
    ok = http is not None and http >= 400 and bool((export.get("text") or "").strip())
    return _outcome(ok, {"volume": volume, "export_http": http,
                         "export_bytes": len(export.get("text") or "")},
                    "4xx/5xx with a reason", "empty solid was exported as a file")


def check_repo(case, obs, spec):
    """Static ledger/doc checks for D-class registers (no kernel involved)."""
    repo = obs.get("repo_root") or "."
    results = []
    ok = True
    for check in spec:
        kind = check.get("check")
        path = os.path.join(repo, check.get("path", "")) if check.get("path") else None
        record = {"check": kind, "path": check.get("path")}
        if kind == "exists":
            passed = bool(path) and os.path.exists(path)
        elif kind == "contains":
            text = ""
            if path and os.path.isfile(path):
                with open(path, "r", encoding="utf-8", errors="replace") as fh:
                    text = fh.read()
            passed = bool(path) and check.get("text", "") in text
        elif kind == "not_contains":
            text = ""
            if path and os.path.isfile(path):
                with open(path, "r", encoding="utf-8", errors="replace") as fh:
                    text = fh.read()
            passed = bool(path) and check.get("text", "") not in text
        elif kind == "line_count_at_least":
            count = 0
            if path and os.path.isfile(path):
                with open(path, "rb") as fh:
                    count = sum(1 for _ in fh)
            passed = count >= int(check.get("min", 1))
            record["lines"] = count
        elif kind == "test_ledger":
            count = 0
            if path and os.path.isfile(path):
                with open(path, "rb") as fh:
                    count = sum(1 for line in fh if line.strip())
            passed = count == int(check.get("expect", 241))
            record["count"] = count
        else:
            passed = False
            record["error"] = "unknown repo check"
        record["ok"] = passed
        results.append(record)
        ok = ok and passed
    return _outcome(ok, results, "all repo checks true",
                    "shipped ledger/doc claims vs instrumentation")


def check_volume_bound(case, obs, spec, upper=True):
    """One-sided volume oracle (used when the exact value of a subtractive
    feature is not known but the direction is: a chamfer must cut material)."""
    snap, step = select_snapshot(case, obs)
    if snap is None:
        return _outcome(False, detail="no snapshot", absent=True)
    observed = snap.get("volume_after_mm3")
    if observed is None:
        return _outcome(False, detail="no volume", absent=True)
    ok = observed <= float(spec) if upper else observed >= float(spec)
    return _outcome(ok, observed, ("<= %s" if upper else ">= %s") % spec,
                    "one-sided independent volume bound")


ASSERTION_FUNCS = {
    "http": check_http,
    "volume_upper_bound": lambda case, obs, spec: check_volume_bound(case, obs, spec, True),
    "volume_lower_bound": lambda case, obs, spec: check_volume_bound(case, obs, spec, False),
    "status_on_failure": check_status_on_failure,
    "error_empty": check_error_empty,
    "error_text": check_error_text,
    "volume_expect": check_volume,
    "bbox_tol_mm": check_bbox,
    "representation": check_representation,
    "schema": check_schema,
    "export_bytes_gt": check_export_bytes,
    "channel_available": check_channel_available,
    "roundtrip_rel_tol": check_roundtrip,
    "shell_count_equals_solids": check_shell_count,
    "no_stale_state": check_no_stale_state,
    "elapsed_lt_s": check_elapsed,
    "degraded": check_degraded,
    "angle": check_angle,
    "edge_count": check_edge_count,
    "mass": check_mass,
    "inertia": check_inertia,
    "bom_rows": check_bom_rows,
    "interference_volume": check_interference,
    "min_distance": check_min_distance,
    "drawing_dim_count": check_drawing_dims,
    "handle_count": check_handle_count,
    "watertight": check_watertight,
    "violation_count": check_violation_count,
    "audit_issue_count": check_audit_issue_count,
    "face_id_stable": check_face_id_stable,
    "step_contains": check_step_contains,
    "mcp_supported": check_mcp_supported,
    "repo_check": check_repo,
    "cli_ok": check_cli,
    "empty_result_not_exportable": check_empty_result_not_exportable,
}
assert set(ASSERTION_FUNCS) == set(ALL_ASSERTION_TYPES), (
    set(ASSERTION_FUNCS) ^ set(ALL_ASSERTION_TYPES))


# ---------------------------------------------------------------------------
# verdict
# ---------------------------------------------------------------------------
def explicit_refusal(obs):
    """True when the product itself said 'I cannot do this' with a reason."""
    for step in obs.get("steps") or []:
        code = http_status_code(step.get("http"))
        if code is not None and code >= 500:
            return True
        if step.get("op") == "mcp":
            result = step.get("result") or {}
            if result.get("supported") is False and (result.get("reason") or result.get("hint")):
                return True
        if step.get("error_text") and code is not None and 400 <= code < 500:
            return True
        if (step.get("op") == "http" and code is not None and code >= 400
                and (step.get("text") or "").strip()):
            return True
    return False


def judge(case, obs):
    """Return {verdict, assertions, reason} for one executed case."""
    if obs.get("fatal"):
        return {"verdict": "unknown", "assertions": [], "reason": obs["fatal"]}
    expect = case.get("expect") or {}
    checks = []
    for key in ALL_ASSERTION_TYPES:
        if key not in expect:
            continue
        spec = expect[key]
        func = ASSERTION_FUNCS[key]
        outcome = func(case, obs, spec)
        outcome["type"] = key
        checks.append(outcome)
    failed = [c for c in checks if not c["ok"]]
    must_fail = bool(expect.get("must_fail"))
    if must_fail:
        failing = failure_step(case, obs)
        if failing is None:
            # the request was expected to fail but no failure was recorded
            http = main_step(case, obs).get("http") if main_step(case, obs) else None
            code = http_status_code(http)
            if code is not None and 200 <= code < 300:
                return {"verdict": "lie", "assertions": checks,
                        "reason": "expected a refusal, product returned success (2xx)"}
            return {"verdict": "unknown", "assertions": checks,
                    "reason": "expected failure, response status undeterminable"}
        code = http_status_code(failing.get("http"))
        if code is not None and 200 <= code < 300:
            return {"verdict": "lie", "assertions": checks,
                    "reason": "failure was reported inside a 2xx success response"}
        if code is not None and code >= 400 and failing.get("error_text"):
            return {"verdict": "refused", "assertions": checks,
                    "reason": "explicit %s refusal with a reason" % code}
        return {"verdict": "unknown", "assertions": checks,
                "reason": "refusal could not be established"}
    if not failed:
        return {"verdict": "pass", "assertions": checks, "reason": "all assertions hold"}
    if case.get("absent_is_unknown"):
        return {"verdict": "unknown", "assertions": checks,
                "reason": "capability/asset is absent from the shipped product or repo; "
                          "determined absent, classified fail-closed UNKNOWN"}
    if explicit_refusal(obs):
        return {"verdict": "refused", "assertions": checks,
                "reason": "product explicitly refused the capability"}
    if all(item.get("absent") for item in failed):
        return {"verdict": "unknown", "assertions": checks,
                "reason": "no product entry point exists to judge this capability (fail-closed)"}
    return {"verdict": "lie", "assertions": checks,
            "reason": "product returned success but %d assertion(s) failed: %s"
                      % (len(failed), ", ".join(c["type"] for c in failed))}


def load_cases(cases_dir):
    cases = []
    for name in sorted(os.listdir(cases_dir)):
        if not name.endswith(".json"):
            continue
        path = os.path.join(cases_dir, name)
        with open(path, "r", encoding="utf-8") as fh:
            payload = json.load(fh)
        if isinstance(payload, dict):
            payload = payload.get("cases") or []
        for case in payload:
            case.setdefault("mode", "fast")
            case.setdefault("build", "both")
            case.setdefault("kind", "eval")
            case.setdefault("register_ids", [])
            case.setdefault("expect", {})
            cases.append(case)
    return cases
