#!/usr/bin/env python
"""Deep-test driver for the AETHER CAD HTTP product API.

Starts (or attaches to) `aether-app --serve <port>` and speaks ONLY the shipped
HTTP endpoints. No private kernel calls.

Endpoints used:
  GET  /api/health
  POST /api/evaluate          {"source_code": str, "include_mesh": bool}
  GET  /api/snapshot/<i>/binary
  POST /api/export/<kind>     stp igs dxf hlr_dxf hlr_svg stl
  POST /api/mcp               JSON-RPC tools/call
"""
import hashlib
import json
import os
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request

ROOT = "G:/newcad"
WORK = ROOT + "/target/deep-c"
EXE_DEFAULT = ROOT + "/target/audit-a/aether-app-analytic.exe"
EXE_OCCT = ROOT + "/target/audit-a/aether-app-occt.exe"
TMP = ROOT + "/target/tmp"


def wait_port(port, timeout=60):
    t0 = time.time()
    while time.time() - t0 < timeout:
        try:
            s = socket.create_connection(("127.0.0.1", port), 0.25)
            s.close()
            return True
        except OSError:
            time.sleep(0.1)
    return False


class Server:
    def __init__(self, exe, port, label=""):
        self.exe = exe
        self.port = port
        self.label = label
        os.makedirs(TMP, exist_ok=True)
        env = dict(os.environ)
        env["TMP"] = TMP
        env["TEMP"] = TMP
        env["RUST_MIN_STACK"] = "33554432"
        env["RUST_BACKTRACE"] = "0"
        self.log_f = open("%s/logs/%s_%d.log" % (WORK, "srv" + label, port), "wb")
        self.proc = subprocess.Popen(
            [exe, "--serve", str(port)],
            stdout=self.log_f,
            stderr=subprocess.STDOUT,
            cwd=ROOT,
            env=env,
        )
        if not wait_port(port, 90):
            raise RuntimeError("server %s:%d did not come up" % (exe, port))
        self._wait_health(90)

    def _wait_health(self, timeout=90):
        t0 = time.time()
        while time.time() - t0 < timeout:
            try:
                st, data, _ = self.req("GET", "/api/health", b"")
                if st == 200:
                    return
            except Exception:
                pass
            if self.proc.poll() is not None:
                raise RuntimeError("server exited early rc=%s" % self.proc.returncode)
            time.sleep(0.1)
        raise RuntimeError("health endpoint never came up")

    def req(self, method, path, body=b"", ctype="application/json", timeout=600):
        url = "http://127.0.0.1:%d%s" % (self.port, path)
        r = urllib.request.Request(url, data=body, method=method)
        if body:
            r.add_header("Content-Type", ctype)
        t0 = time.time()
        try:
            with urllib.request.urlopen(r, timeout=timeout) as resp:
                return resp.status, resp.read(), time.time() - t0
        except urllib.error.HTTPError as exc:
            return -exc.code, exc.read(), time.time() - t0

    def evaluate(self, source, include_mesh=False, timeout=600):
        body = json.dumps({"source_code": source, "include_mesh": bool(include_mesh)}).encode("utf-8")
        st, data, dt = self.req("POST", "/api/evaluate", body, timeout=timeout)
        return st, data, dt

    def evaluate_json(self, source, include_mesh=False, timeout=600):
        st, data, dt = self.evaluate(source, include_mesh, timeout)
        try:
            j = json.loads(data)
        except Exception:
            j = None
        return {"http": st, "bytes": len(data), "secs": round(dt, 3), "json": j, "raw": None if j else data[:4000].decode("utf-8", "replace")}

    def export(self, kind, out_path, timeout=600):
        st, data, dt = self.req("POST", "/api/export/" + kind, b"{}", timeout=timeout)
        os.makedirs(os.path.dirname(out_path), exist_ok=True)
        with open(out_path, "wb") as fh:
            fh.write(data)
        return {
            "kind": kind,
            "http": st,
            "bytes": len(data),
            "sha256": hashlib.sha256(data).hexdigest()[:16],
            "secs": round(dt, 3),
            "head": data[:400].decode("utf-8", "replace") if kind not in ("stl",) else "",
        }

    def mcp(self, name, args=None, timeout=600):
        payload = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                   "params": {"name": name, "arguments": args or {}}}
        st, data, dt = self.req("POST", "/api/mcp", json.dumps(payload).encode("utf-8"), timeout=timeout)
        try:
            j = json.loads(data)
        except Exception:
            j = None
        return {"http": st, "bytes": len(data), "secs": round(dt, 3), "json": j, "raw": None if j else data[:2000].decode("utf-8", "replace")}

    def close(self):
        try:
            self.proc.terminate()
            self.proc.wait(timeout=10)
        except Exception:
            try:
                self.proc.kill()
            except Exception:
                pass
        try:
            self.log_f.close()
        except Exception:
            pass


# ---------------------------------------------------------------------------
# response summarisation
# ---------------------------------------------------------------------------
def summarize(ev):
    """Compact, lossless-enough summary of one /api/evaluate response."""
    out = {"http": ev["http"], "bytes": ev["bytes"], "secs": ev["secs"]}
    j = ev["json"]
    if j is None:
        out["parse_error"] = True
        out["raw_head"] = ev["raw"]
        return out
    out["top_keys"] = sorted(j.keys())
    # error surfaces
    err = j.get("error")
    if err is None and isinstance(j.get("evaluation"), dict):
        err = j["evaluation"].get("error")
    out["error"] = err
    for k in ("diagnostics", "compiler_diagnostics", "issues", "dfm", "health"):
        if k in j:
            out[k] = j[k]
    snaps = j.get("snapshots") or []
    steps = []
    for s in snaps:
        mesh = s.get("main_solid_mesh") or {}
        faces = s.get("faces") or []
        edges = s.get("edges") or []
        steps.append({
            "i": s.get("step_index"),
            "feature": s.get("feature_name"),
            "op": s.get("op_kind"),
            "vol": s.get("volume_after_mm3"),
            "dvol": s.get("volume_delta_mm3"),
            "area": s.get("surface_area_mm2"),
            "com": s.get("center_of_mass_mm") or s.get("center_of_mm"),
            "bbox_min": s.get("bbox_min_mm"),
            "bbox_max": s.get("bbox_max_mm"),
            "watertight": s.get("is_watertight"),
            "faces": len(faces),
            "face_kinds": _count_kinds(faces),
            "edges": len(edges),
            "tris": len(mesh.get("indices") or []) // 3,
            "verts": len(mesh.get("positions") or []) // 3,
            "healing_warning": s.get("healing_warning"),
            "euler": s.get("euler_characteristic"),
            "cache_hit": s.get("cache_hit"),
        })
    out["step_count"] = len(steps)
    out["steps"] = steps
    out["params"] = j.get("parameters") or j.get("params")
    return out


def _count_kinds(faces):
    kinds = {}
    for f in faces:
        k = f.get("surface_kind") or f.get("kind") or "?"
        kinds[k] = kinds.get(k, 0) + 1
    return kinds


# ---------------------------------------------------------------------------
# independent verification helpers
# ---------------------------------------------------------------------------
def parse_ascii_stl(path):
    """Return list of triangles as tuples of 3 (x,y,z)."""
    tris = []
    cur = []
    with open(path, "r", errors="replace") as fh:
        for line in fh:
            line = line.strip()
            if line.startswith("vertex "):
                p = line.split()
                cur.append((float(p[1]), float(p[2]), float(p[3])))
                if len(cur) == 3:
                    tris.append(tuple(cur))
                    cur = []
    return tris


def stl_metrics(path):
    tris = parse_ascii_stl(path)
    vol = 0.0
    area = 0.0
    edges = {}
    for a, b, c in tris:
        vol += (a[0] * (b[1] * c[2] - b[2] * c[1])
                - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0
        ux, uy, uz = b[0] - a[0], b[1] - a[1], b[2] - a[2]
        vx, vy, vz = c[0] - a[0], c[1] - a[1], c[2] - a[2]
        cx, cy, cz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
        area += 0.5 * (cx * cx + cy * cy + cz * cz) ** 0.5
        for p, q in ((a, b), (b, c), (c, a)):
            k = (p, q) if p <= q else (q, p)
            edges[k] = edges.get(k, 0) + 1
    boundary = sum(1 for v in edges.values() if v == 1)
    nonmanifold = sum(1 for v in edges.values() if v > 2)
    verts = set()
    for a, b, c in tris:
        verts.update((a, b, c))
    e = len(edges)
    v = len(verts)
    f = len(tris)
    return {
        "tris": tris and len(tris) or 0,
        "volume": vol,
        "area": area,
        "boundary_edges": boundary,
        "nonmanifold_edges": nonmanifold,
        "euler_char": v - e + f,
        "unique_vertices": v,
        "unique_edges": e,
        "watertight_mesh": boundary == 0 and nonmanifold == 0,
    }


def step_stats(path):
    """Count STEP entity types + schema + BREP kind, from raw text."""
    with open(path, "r", errors="replace") as fh:
        txt = fh.read()
    import re
    ents = {}
    for m in re.finditer(r"=\s*([A-Z_0-9]+)\s*\(", txt):
        t = m.group(1)
        ents[t] = ents.get(t, 0) + 1
    schema = ""
    m = re.search(r"FILE_SCHEMA\s*\(\s*\(\s*'([^']+)'", txt)
    if m:
        schema = m.group(1)
    man = ents.get("MANIFOLD_SOLID_BREP", 0)
    fac = ents.get("FACETED_BREP", 0)
    kind = "MANIFOLD" if man and not fac else ("FACETED" if fac and not man else
                                               ("MIXED" if man and fac else "NONE"))
    planes = ents.get("PLANE", 0)
    cyls = ents.get("CYLINDRICAL_SURFACE", 0)
    spheres = ents.get("SPHERICAL_SURFACE", 0)
    tori = ents.get("TOROIDAL_SURFACE", 0)
    bspl = ents.get("B_SPLINE_SURFACE_WITH_KNOTS", 0)
    pcurves = ents.get("PCURVE", 0) + ents.get("SURFACE_CURVE", 0) + ents.get("SEAM_CURVE", 0)
    surfaces = planes + cyls + spheres + tori + bspl
    return {
        "bytes": len(txt),
        "schema": schema,
        "brep_kind": kind,
        "MANIFOLD_SOLID_BREP": man,
        "FACETED_BREP": fac,
        "PLANE": planes,
        "CYLINDRICAL_SURFACE": cyls,
        "SPHERICAL_SURFACE": spheres,
        "TOROIDAL_SURFACE": tori,
        "B_SPLINE_SURFACE": bspl,
        "surfaces_total": surfaces,
        "cyl_ratio": (cyls / surfaces) if surfaces else 0.0,
        "PCURVE_like": pcurves,
        "ADVANCED_FACE": ents.get("ADVANCED_FACE", 0),
        "CLOSED_SHELL": ents.get("CLOSED_SHELL", 0),
        "entity_total": sum(ents.values()),
        "names": {k: v for k, v in ents.items() if k in (
            "CARTESIAN_POINT", "DIRECTION", "AXIS2_PLACEMENT_3D", "EDGE_CURVE",
            "VERTEX_POINT", "ORIENTED_EDGE", "CIRCLE", "LINE")},
    }


def dxf_stats(path):
    with open(path, "r", errors="replace") as fh:
        lines = [l.strip() for l in fh.read().splitlines()]
    types = {}
    i = 0
    while i < len(lines) - 1:
        if lines[i] == "0":
            types[lines[i + 1]] = types.get(lines[i + 1], 0) + 1
            i += 2
        else:
            i += 1
    return {"bytes": os.path.getsize(path), "entities": types,
            "has_DIMENSION": types.get("DIMENSION", 0) > 0,
            "has_TEXT": types.get("TEXT", 0) + types.get("MTEXT", 0) > 0,
            "has_INSERT": types.get("INSERT", 0) > 0}


def svg_stats(path):
    with open(path, "r", errors="replace") as fh:
        txt = fh.read()
    import re
    return {"bytes": len(txt),
            "lines": len(re.findall(r"<line", txt)),
            "paths": len(re.findall(r"<path", txt)),
            "circles": len(re.findall(r"<circle", txt)),
            "text": len(re.findall(r"<text", txt)),
            "raw_head": txt[:200]}


def write_json(path, obj):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(obj, fh, indent=1, ensure_ascii=False)


if __name__ == "__main__":
    print("library module; see run_matrix.py")
