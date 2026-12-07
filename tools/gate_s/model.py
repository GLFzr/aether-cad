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
    # WP0.3 (D01/D17): the export bundle's *reported* schema vs the FILE_SCHEMA the shipped
    # bytes declare. Additive assertion type; no existing case uses it.
    # merged by gate-fix after the v2 freeze under case_change_records/0004-...
    "bundle_schema_matches_file",
]
# `volume_rel_tol` is the tolerance parameter of the `volume_expect` check (GATE_S_SPEC §2
# lists it next to volume_expect); it is not a standalone executable assertion.
EXECUTABLE_BASE = [name for name in BASE_ASSERTIONS if name != "volume_rel_tol"]
ALL_ASSERTION_TYPES = EXECUTABLE_BASE + PLANNED_ADDITIONS + AUDIT_ADDITIONS

# ---------------------------------------------------------------------------
# case build labels / expansion (WP-X1, D-039 + D-045)
# ---------------------------------------------------------------------------
# `build` is the primary build label (v1-v3 frozen semantics): `both` expands to
# analytic+default.  `also_builds` is the WP-X1 *additive, optional* field: extra
# labels the same assertion group must also execute on, so a build-agnostic
# product-capability case produces real evidence on the shipped product default
# (D-039) without losing its historical analytic-side measurement.
VALID_BUILDS = ("analytic", "default", "occt", "both")
BUILD_EXPANSIONS = {
    "both": ["analytic", "default"],
    "analytic": ["analytic"],
    "default": ["default"],
    "occt": ["occt"],
}
# `occt` is the legacy label of the same shipped binary as `default` (WP-K5/D-032);
# the family is the identity used for de-duplication and per-build reporting.
BUILD_FAMILY = {"analytic": "analytic", "default": "default", "occt": "default"}


def build_family(build):
    """Canonical build family: legacy `occt` is the same binary as product `default`."""
    return BUILD_FAMILY.get(build, build)


def expand_build(build):
    """Expand one build label (`both` -> analytic+default); unknown -> []."""
    return list(BUILD_EXPANSIONS.get(build, []))


def validate_build_fields(case, source="?"):
    """Fail closed on unknown/duplicated build labels in one case."""
    build = case.get("build")
    if build not in BUILD_EXPANSIONS:
        raise ValueError("%s: case %r has unknown build label %r (allowed: %s)"
                         % (source, case.get("id"), build, ", ".join(VALID_BUILDS)))
    also = case.get("also_builds")
    if also is None:
        return
    if not isinstance(also, list) or not all(isinstance(label, str) for label in also):
        raise ValueError("%s: case %r `also_builds` must be a list of build labels"
                         % (source, case.get("id")))
    unknown = sorted({label for label in also if label not in BUILD_EXPANSIONS})
    if unknown:
        raise ValueError("%s: case %r `also_builds` has unknown label(s): %s"
                         % (source, case.get("id"), ", ".join(unknown)))
    primary = {build_family(label) for label in expand_build(build)}
    seen = set()
    for label in also:
        for expanded in expand_build(label):
            family = build_family(expanded)
            if family in primary:
                raise ValueError(
                    "%s: case %r `also_builds` entry %r is redundant with its primary "
                    "build %r (same build family %r); remove it instead of running the "
                    "same binary twice" % (source, case.get("id"), label, build, family))
            if family in seen:
                raise ValueError("%s: case %r `also_builds` repeats build family %r"
                                 % (source, case.get("id"), family))
            seen.add(family)


def case_builds(case):
    """Ordered, de-duplicated build labels this case must execute on.

    Backward compatible: without `also_builds` this is exactly the v3 mapping
    (`both` -> analytic+default, anything else -> itself).  With `also_builds`,
    extra labels are appended unless their canonical family is already present
    (`occt` == `default` is the same binary, so it is never run twice).
    """
    out = expand_build(case.get("build"))
    families = {build_family(label) for label in out}
    for label in case.get("also_builds") or []:
        for expanded in expand_build(label):
            family = build_family(expanded)
            if family in families:
                continue
            out.append(expanded)
            families.add(family)
    return out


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
    """Match an HTTP status against the Gate-S status specification.

    Supported forms (GATE_S_SPEC §2 / NEXT_ROUND_PLAN_V3 §4.1):
      * class ranges: ``"2xx"``, ``"4xx"``, ``"5xx"``, ``"non-2xx"``;
      * exact codes: ``200`` / ``"409"``;
      * alternatives joined by ``|``: ``"4xx|5xx"`` — the specification used by
        37 ``status_on_failure`` cases and S3's ``http`` block.  The v1 parser
        compared the whole string against the code, so every one of those
        assertions failed even when the product refused correctly (REVIEW §①-2).
      * lists/tuples of any of the above.
    """
    code = http_status_code(value)
    if code is None:
        return False
    if isinstance(spec, bool):
        return False
    if isinstance(spec, int):
        return code == spec
    if isinstance(spec, (list, tuple)):
        return any(status_matches(code, s) for s in spec)
    spec = str(spec).strip()
    if "|" in spec:
        return any(status_matches(code, part.strip()) for part in spec.split("|")
                   if part.strip())
    if spec == "2xx":
        return 200 <= code < 300
    if spec == "4xx":
        return 400 <= code < 500
    if spec == "5xx":
        return 500 <= code < 600
    if spec == "non-2xx":
        return not (200 <= code < 300)
    try:
        return code == int(spec)
    except ValueError:
        return False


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
    """The evaluate step that carries the failure the case expected.

    v2 (REVIEW §④-3): only ``evaluate`` steps are candidates.  A later export
    step may fail as a *consequence* of an earlier refusal (S3: 422 evaluate,
    then the export answers 409 after the workspace was cleared).  Picking the
    last non-2xx step would hide both the refusal reason and the stale-snapshot
    evidence the honesty assertions are about.
    """
    steps = obs.get("steps") or []
    explicit = case.get("expect", {}).get("failure_step")
    if explicit is not None:
        idx = int(explicit)
        if -len(steps) <= idx < len(steps):
            return steps[idx]
    for step in reversed(steps):
        if step.get("op") != "evaluate":
            continue
        code = http_status_code(step.get("http"))
        if step.get("error_text") or (code is not None and code >= 400):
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


def _schema_class(schema_text):
    """Classify one declared FILE_SCHEMA the way contract D17's `StepSchema` does.

    Returns "AP242" / "AP214" / "AP203", or the verbatim declaration for anything else.
    """
    text = (schema_text or "").strip()
    upper = text.upper()
    if "AP242" in upper:
        return "AP242"
    if "AP214" in upper or "AUTOMOTIVE_DESIGN" in upper:
        return "AP214"
    if "AP203" in upper or "CONFIG_CONTROL_DESIGN" in upper:
        return "AP203"
    return text


def check_bundle_schema_matches_file(case, obs, spec):
    """D01/D17: the schema the export bundle *reports* must be the schema its STEP bytes declare.

    `spec` is `{"tool": <mcp tool name>, "any_of": [...]}` (the tool defaults to the manufacturing
    bundle export). The **oracle is the shipped bytes**: the `FILE_SCHEMA` line of the STEP file the
    product returned; the **claim** is the bundle's measured `schema` field. A 2xx bundle that
    carries no measured schema is a failure, not "unknown": D17 rule 4 says a serialised result
    must be able to state which schema it is, and the pre-WP0.3 product only echoed the requested
    `ap242` flag (`requested_ap242` below) — which is exactly the lie this assertion catches.
    """
    tool = "aether_export_manufacturing_bundle"
    allowed = None
    if isinstance(spec, dict):
        tool = spec.get("tool", tool)
        allowed = spec.get("any_of")
    elif isinstance(spec, str) and spec:
        tool = spec

    step = (obs.get("mcp") or {}).get(tool)
    if step is None:
        return _outcome(False, detail="no MCP step for %r" % tool, absent=True)
    result = step.get("result")
    if not isinstance(result, dict):
        return _outcome(False, {"jsonrpc_error": step.get("jsonrpc_error")}, spec,
                        "MCP export bundle result", absent=True)

    reported_raw = result.get("schema")
    if reported_raw is None and isinstance(result.get("bundle_info"), dict):
        reported_raw = result["bundle_info"].get("schema")
    reported = _schema_class(reported_raw) if isinstance(reported_raw, str) else None
    observed = {"reported": reported, "reported_raw": reported_raw,
                "requested_ap242": result.get("ap242"), "tool": tool}

    # Oracle: the shipped STEP bytes. Prefer the export channel (what a customer downloads); fall
    # back to the bytes embedded in the bundle payload when the case has no export step.
    text = export_text(obs, "stp")
    observed["oracle"] = "export"
    if text is None:
        text = (result.get("bundle") or {}).get("stp")
        observed["oracle"] = "bundle"
    if not isinstance(text, str) or not text:
        observed["error"] = "no STEP bytes to read FILE_SCHEMA from"
        return _outcome(False, observed, spec, "bundle schema vs FILE_SCHEMA", absent=True)

    info = parse_step(text)
    actual_raw = info["schema"] if info else ""
    actual = _schema_class(actual_raw)
    observed["actual"] = actual
    observed["actual_raw"] = actual_raw

    ok = reported is not None and reported == actual and (not allowed or reported in allowed)
    return _outcome(
        ok,
        observed,
        {"reported_must_equal_file_schema": True, "any_of": allowed},
        "bundle-reported schema must equal the FILE_SCHEMA the STEP bytes declare (D17 rule 4)",
    )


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
    """Lossy/simplified results must carry a `degraded` flag.

    v4 (WP-X1, D-045 instrument extension): a dict spec with
    ``{"snapshot": "last", "expect": true|false}`` reads the flag of the *selected
    snapshot* (default: last one) instead of the first `degraded` flag anywhere in
    the evaluate document.  This is required for multi-feature pipelines where the
    final feature (e.g. an analytic fillet fallback) is the degraded one: the old
    whole-document scan found snapshot 0's `degraded:false` and reported LIE even
    though the product had honestly disclosed the degradation (`S16`).  A plain
    boolean spec keeps the frozen v1-v3 behaviour unchanged.
    """
    if isinstance(spec, dict) and spec.get("snapshot") == "last":
        snap, _step = select_snapshot(case, obs)
        if snap is None:
            return _outcome(False, detail="no snapshot", absent=True)
        honesty = snap.get("representation_honesty") or {}
        found = honesty.get("degraded")
        if found is None and "degraded" in snap:
            found = snap.get("degraded")
        if found is None:
            return _outcome(False, {"honesty": honesty}, spec,
                            "last snapshot carries no degraded flag", absent=True)
        want = bool(spec.get("expect", True))
        ok = bool(found) == want
        return _outcome(ok, {"degraded": bool(found),
                             "path": "snapshots[-1]/representation_honesty/degraded"},
                        want, "last snapshot must/must not be flagged degraded")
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


def _mass_to_kg(value, path):
    """Normalise a mass reading to kg from the field name that carried it.

    v2 (REVIEW §④-5): the product may report kg, g or mg; v1 compared the raw
    number against a kg oracle without looking at the unit, so a correct 3140 g
    reading would have been judged wrong (and a 3.14 g reading right).
    """
    key = (path or "").rsplit("/", 1)[-1].lower()
    if "mg" in key:
        return value / 1e6, key
    if key.endswith("_g") or key in ("mass_g", "mass_grams", "grams"):
        return value / 1e3, key
    return value, key


def _numeric_vector(value):
    """Return a flat list of finite floats when `value` is a numeric vector."""
    if not isinstance(value, (list, tuple)) or not value:
        return None
    out = []
    for item in value:
        if isinstance(item, bool) or not isinstance(item, (int, float)):
            return None
        number = float(item)
        if not math.isfinite(number):
            return None
        out.append(number)
    return out


def _find_tensor(payload, name_part):
    """Find an inertia-like tensor: a numeric vector of 6 or 9 entries.

    Accepts either a bare list or a dict with a nested ``tensor``/``matrix``/
    ``values`` vector.  A null / non-numeric / wrongly sized value is NOT a
    tensor — ``{"inertia": null}`` must never count as a measurement (v1 did).
    """
    if payload is None:
        return None, None
    for path, value in _walk(payload):
        key = path.rsplit("/", 1)[-1].lower()
        if name_part not in key:
            continue
        vector = _numeric_vector(value)
        if vector is None and isinstance(value, dict):
            for subkey in ("tensor", "matrix", "values", "components", "inertia"):
                vector = _numeric_vector(value.get(subkey))
                if vector is not None:
                    path = path + "/" + subkey
                    break
        if vector is not None and len(vector) in (6, 9):
            return vector, path
    return None, None


def check_mass(case, obs, spec):
    evaluate = eval_json(last_evaluate(obs))
    bundle = obs.get("bundle_export")
    value, path = find_number(evaluate, ["mass_kg", "mass", "mass_g", "mass_mg"])
    if value is None:
        value, path = find_number(bundle, ["mass_kg", "mass", "mass_g", "mass_mg"])
    if value is None:
        value, path = find_number(obs.get("mcp"), ["mass_kg", "mass", "mass_g", "mass_mg"])
    if not isinstance(spec, dict) or "expect" not in spec:
        return _outcome(False, "absent", "mass oracle",
                        "mass assertion has no independent oracle (expect/rel_tol); "
                        "existence of a field is not a verification", absent=True)
    expected = float(spec["expect"])
    rel = float(spec.get("rel_tol", 1e-3))
    if value is None:
        return _outcome(False, "absent", expected, "mass/density product export is absent", absent=True)
    kg, unit_key = _mass_to_kg(value, path)
    ok = _almost_equal(kg, expected, rel)
    return _outcome(ok, {"mass_kg": kg, "raw": value, "path": path, "unit_key": unit_key},
                    {"expect_kg": expected, "rel_tol": rel},
                    "mass from product export vs closed-form oracle")


def check_inertia(case, obs, spec):
    payloads = [eval_json(last_evaluate(obs)), obs.get("bundle_export"), obs.get("mcp")]
    found = None
    where = None
    for payload in payloads:
        found, where = _find_tensor(payload, "inertia")
        if found is not None:
            break
    if found is None:
        return _outcome(False, "absent", "inertia tensor",
                        "inertia tensor is absent from every product surface", absent=True)
    spec = spec if isinstance(spec, dict) else {}
    expect = _numeric_vector(spec.get("expect"))
    if expect is None:
        # v2: without an independent oracle, presence of a numeric tensor is not
        # a verification.  Fail-closed UNKNOWN until a closed-form tensor exists.
        return _outcome(False, {"tensor": found, "path": where}, "closed-form inertia tensor",
                        "inertia tensor present, but the case carries no independent oracle "
                        "(expect) — numeric correctness is unverified; judged UNKNOWN",
                        absent=True)
    if len(expect) != len(found):
        return _outcome(False, {"tensor": found, "expect": expect}, expect,
                        "inertia tensor shape mismatch")
    rel = float(spec.get("rel_tol", 1e-3))
    ok = all(_almost_equal(a, b, rel) for a, b in zip(found, expect))
    return _outcome(ok, {"tensor": found, "path": where}, {"expect": expect, "rel_tol": rel},
                    "inertia tensor vs closed-form oracle")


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
    if not isinstance(spec, dict) or "expect" not in spec:
        # v2 (REVIEW §④-5): a number alone is not a verification; without an
        # independent oracle the measurement stays UNKNOWN instead of PASS.
        return _outcome(False, {"distance": found, "path": path}, "independent distance oracle",
                        "distance measured but the case carries no independent oracle (expect); "
                        "numeric correctness is unverified; judged UNKNOWN", absent=True)
    expected = float(spec["expect"])
    tol = float(spec.get("tol", spec.get("rel_tol", 1e-3)))
    ok = abs(found - expected) <= tol
    return _outcome(ok, {"distance": found, "path": path},
                    {"expect": expected, "tol": tol}, "solid distance vs independent oracle")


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
        if "expect_min" not in spec and "expect_max" not in spec:
            # v2 (REVIEW §④-5): an empty range says nothing, so it can never PASS.
            return _outcome(False, count, "min/max issue-count oracle",
                            "audit_issue_count carries neither expect_min nor expect_max; "
                            "no independent oracle, judged UNKNOWN", absent=True)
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
    """Static ledger/doc checks for D-class registers (no kernel involved).

    v2.1 (REVIEW_v2 §⑤-7): a failure caused by a *missing path* is marked absent
    (so `absent_is_unknown` may fail-closed-downgrade it), while a content
    mismatch in an existing file is a real failure (not absent).  This stops the
    old blanket "any repo_check failure can be downgraded" hole.
    """
    repo = obs.get("repo_root") or "."
    results = []
    ok = True
    for check in spec:
        kind = check.get("check")
        path = os.path.join(repo, check.get("path", "")) if check.get("path") else None
        record = {"check": kind, "path": check.get("path"), "missing": False}
        exists = bool(path) and os.path.exists(path)
        if kind == "exists":
            passed = exists
            record["missing"] = not passed
        elif kind in ("contains", "not_contains", "line_count_at_least", "test_ledger"):
            if not (path and os.path.isfile(path)):
                record["missing"] = True
                passed = False
            else:
                if kind == "contains":
                    with open(path, "r", encoding="utf-8", errors="replace") as fh:
                        text = fh.read()
                    passed = check.get("text", "") in text
                elif kind == "not_contains":
                    with open(path, "r", encoding="utf-8", errors="replace") as fh:
                        text = fh.read()
                    passed = check.get("text", "") not in text
                elif kind == "line_count_at_least":
                    count = 0
                    with open(path, "rb") as fh:
                        count = sum(1 for _ in fh)
                    passed = count >= int(check.get("min", 1))
                    record["lines"] = count
                else:  # test_ledger
                    count = 0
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
    failed_records = [record for record in results if not record["ok"]]
    absent = bool(failed_records) and all(record.get("missing") for record in failed_records)
    return _outcome(ok, results, "all repo checks true",
                    "shipped ledger/doc claims vs instrumentation", absent=absent)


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
    "bundle_schema_matches_file": check_bundle_schema_matches_file,
}
assert set(ASSERTION_FUNCS) == set(ALL_ASSERTION_TYPES), (
    set(ASSERTION_FUNCS) ^ set(ALL_ASSERTION_TYPES))


# ---------------------------------------------------------------------------
# verdict
# ---------------------------------------------------------------------------
def _json_reason(text):
    """Extract a machine-readable reason string from an HTTP payload."""
    if not text:
        return None
    try:
        payload = json.loads(text)
    except (TypeError, ValueError):
        return None
    if not isinstance(payload, dict):
        return None
    error = payload.get("error")
    if isinstance(error, str) and error.strip():
        return error.strip()
    if isinstance(error, dict):
        message = error.get("message")
        if isinstance(message, str) and message.strip():
            return message.strip()
    for key in ("reason", "message", "detail"):
        value = payload.get(key)
        if isinstance(value, str) and value.strip():
            return value.strip()
    return None


def documented_refusal(case, obs):
    """Return (bool, detail) only when the product itself refused with a reason.

    v2 (REVIEW §④-4): the v1 rule returned True for *any* 5xx (even without a
    body) and for any non-2xx ``http`` step with a positive body.  A 5xx is a
    server failure, not an explicit capability refusal, and an unstructured
    body is not a reason.  Accepted here:
      * MCP envelope: ``result.supported is False`` with a reason/hint;
      * HTTP 4xx (client-visible refusal) carrying ``error_text`` or a JSON
        ``error``/``reason`` message.

    v2.1 (REVIEW_v2 §⑤-6): only the case's primary step, its failure step and
    its last evaluate step are considered.  Scanning every auxiliary step let a
    side-channel 4xx turn a genuinely failed positive case into REFUSED and
    inflate ``resolved_ratio``; that fail-open is closed here.
    """
    candidates = []
    for step in (failure_step(case, obs), main_step(case, obs), last_evaluate(obs)):
        if step is not None and all(step is not other for other in candidates):
            candidates.append(step)
    for step in candidates:
        if step.get("op") == "mcp":
            result = step.get("result") or {}
            if result.get("supported") is False and (result.get("reason") or result.get("hint")):
                return True, "mcp %s: %s" % (
                    step.get("name"),
                    str(result.get("reason") or result.get("hint"))[:160])
            continue
        code = http_status_code(step.get("http"))
        if code is None or not (400 <= code < 500):
            continue
        if step.get("error_text"):
            return True, "%s http=%d error=%s" % (
                step.get("op"), code, str(step["error_text"])[:160])
        reason = _json_reason(step.get("text"))
        if reason:
            return True, "%s http=%d reason=%s" % (step.get("op"), code, reason[:160])
    return False, None


def _verdict(verdict, checks, reason, capability_refusal_m=False,
             pass_required_rejection=False):
    result = {"verdict": verdict, "assertions": checks, "reason": reason}
    if capability_refusal_m:
        result["capability_refusal_m"] = True
    if pass_required_rejection:
        # D-018: a must_fail case whose required behaviour IS an explicit refusal.
        # The verdict is PASS (behaviour correct) but the pass is flagged so
        # `fixed_ratio` and `fixed_ratio_strict` can be reported separately.
        result["pass_required_rejection"] = True
    return result


def judge(case, obs):
    """Return {verdict, assertions, reason} for one executed case.

    v2 verdict rules (REVIEW rev-02 §①-2 / §④-3/4/5/6, Lead 2026-12-06):
      * ``must_fail``: the requirement is an explicit refusal.  A clean 4xx
        refusal with a reason and every auxiliary assertion satisfied -> PASS;
        a success (2xx) -> LIE; an unclean refusal (stale snapshots, missing
        reason, wrong status) -> LIE; a 5xx or a refusal without a
        machine-readable reason -> UNKNOWN (not a capability refusal).
      * positive cases: explicit refusals are REFUSED for S/A/R/D classes; for
        M (capability-missing) they are UNKNOWN + ``capability_refusal_m`` so
        the report lists them separately and keeps them out of
        ``resolved_ratio`` (NEXT_ROUND_PLAN_V3 §5.2-4).
      * ``absent_is_unknown`` may only downgrade failures whose evidence is
        genuinely absent (or a repo fixture check); it can no longer hide a
        real behavioural failure (REVIEW §④-6).
      * unknown/misspelt expectation keys fail closed as UNKNOWN instead of
        being silently ignored (REVIEW §④-5).
    """
    if obs.get("fatal"):
        return _verdict("unknown", [], obs["fatal"])
    expect = case.get("expect") or {}
    cls = str(case.get("class") or "").upper()
    unknown_keys = sorted(key for key in expect
                          if key not in EXPECT_PARAMS and key not in ALL_ASSERTION_TYPES)
    if unknown_keys:
        return _verdict("unknown", [],
                        "unknown expectation key(s) %s — typo? fail-closed"
                        % ", ".join(unknown_keys))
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
            step = main_step(case, obs)
            code = http_status_code(step.get("http")) if step else None
            if code is not None and 200 <= code < 300:
                return _verdict("lie", checks,
                                "expected an explicit refusal, product returned success (2xx)")
            return _verdict("unknown", checks,
                            "expected an explicit refusal, no failure status was recorded")
        code = http_status_code(failing.get("http"))
        if code is not None and 200 <= code < 300:
            return _verdict("lie", checks,
                            "failure was reported inside a 2xx success response")
        if code is None:
            return _verdict("unknown", checks, "failure step carried no HTTP status")
        if not (400 <= code < 500):
            return _verdict("unknown", checks,
                            "expected an explicit 4xx refusal with a reason; got %s "
                            "(a 5xx is a server failure, not a capability refusal)" % code)
        if not failing.get("error_text"):
            return _verdict("unknown", checks,
                            "refusal (%s) carried no machine-readable reason" % code)
        if failed:
            hard = [c for c in failed if not c.get("absent")]
            if not hard:
                return _verdict("unknown", checks,
                                "refusal observed but auxiliary evidence is absent: %s"
                                % ", ".join(c["type"] for c in failed))
            return _verdict("lie", checks,
                            "refusal was not clean: %d assertion(s) failed (%s)"
                            % (len(hard), ", ".join(c["type"] for c in hard)))
        if cls == "M":
            return _verdict("unknown", checks,
                            "M-class capability: honest 4xx refusal, but the capability is "
                            "missing and is not counted as resolved (V3 §5.2-4)",
                            capability_refusal_m=True)
        return _verdict("pass", checks,
                        "explicit %s refusal with a reason; every accompanying assertion holds"
                        % code, pass_required_rejection=True)
    if not failed:
        return _verdict("pass", checks, "all assertions hold")
    if case.get("absent_is_unknown"):
        # v2.1 (REVIEW_v2 §⑤-7): only genuinely *absent* evidence may downgrade.
        # check_repo() now marks a missing path as absent; a content mismatch in
        # an existing file stays a real failure (no blanket repo_check pass).
        can_downgrade = all(item.get("absent") for item in failed)
        if can_downgrade:
            return _verdict("unknown", checks,
                            "capability/asset is absent from the shipped product or repo; "
                            "determined absent, classified fail-closed UNKNOWN")
        # fall through: the switch must not launder a real behavioural failure
    refused, detail = documented_refusal(case, obs)
    if refused:
        if cls == "M":
            return _verdict("unknown", checks,
                            "M-class capability missing: product refused explicitly (%s); "
                            "listed as refused_m_class, not counted as resolved (V3 §5.2-4)"
                            % detail, capability_refusal_m=True)
        return _verdict("refused", checks,
                        "product explicitly refused the capability: %s" % detail)
    if all(item.get("absent") for item in failed):
        return _verdict("unknown", checks,
                        "no product entry point exists to judge this capability (fail-closed)")
    return _verdict("lie", checks,
                    "product returned success but %d assertion(s) failed: %s"
                    % (len(failed), ", ".join(c["type"] for c in failed)))


def load_cases(cases_dir):
    """Load and validate the frozen corpus.

    v2 (REVIEW §④-5): validation is part of the instrument's honesty.  A case
    with a typo'd expectation key or with no executable assertion would
    otherwise silently PASS/UNKNOWN; fail closed at load time instead.
    """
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
            validate_build_fields(case, name)
            expect = case["expect"]
            unknown_keys = sorted(key for key in expect
                                  if key not in EXPECT_PARAMS and key not in ALL_ASSERTION_TYPES)
            if unknown_keys:
                raise ValueError("%s: case %r uses unknown expectation key(s): %s"
                                 % (name, case.get("id"), ", ".join(unknown_keys)))
            if not assertion_types_in(expect):
                raise ValueError("%s: case %r carries no executable assertion"
                                 % (name, case.get("id")))
            cases.append(case)
    ids = [c.get("id") for c in cases]
    duplicates = sorted({cid for cid in ids if ids.count(cid) > 1})
    if duplicates:
        raise ValueError("duplicate case id(s): %s" % ", ".join(duplicates))
    return cases
