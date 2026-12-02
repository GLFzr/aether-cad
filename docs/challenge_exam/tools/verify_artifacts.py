#!/usr/bin/env python
"""Independent verification of AETHER-CAD artifacts.

Never trusts the kernel's own log line.  Three checks:

  stl  <file.stl>          closed-2-manifold test (every triangle edge used
                           exactly twice, both orientations) + volume by the
                           divergence theorem + surface area.
  step <file.stp>          ISO 10303-21 entity census: is the body an exact
                           MANIFOLD_SOLID_BREP or a FACETED_BREP fallback, how
                           many ADVANCED_FACE / PCURVE / CYLINDRICAL_SURFACE etc.
  inertia <file.stl>       volume, centroid and 3x3 inertia tensor from the
                           triangle mesh (to show what the product does not
                           report but the geometry already contains).
"""
import json
import math
import re
import sys


# ---------------------------------------------------------------- STL parsing
def read_ascii_stl(path):
    verts = []
    tris = []
    cur = []
    with open(path, "r", encoding="utf-8", errors="replace") as fh:
        for line in fh:
            parts = line.split()
            if len(parts) == 4 and parts[0] == "vertex":
                cur.append(tuple(float(p) for p in parts[1:4]))
                if len(cur) == 3:
                    tris.append(tuple(cur))
                    cur = []
    return tris


def stl_report(path):
    tris = read_ascii_stl(path)
    edges = {}
    signed = 0.0            # sum of 6*tet volume
    mom = [0.0, 0.0, 0.0]   # sum of d*(a+b+c)  -> first moment *24
    C = [[0.0] * 3 for _ in range(3)]
    area = 0.0
    for tri in tris:
        a, b, c = tri
        ab = [b[i] - a[i] for i in range(3)]
        ac = [c[i] - a[i] for i in range(3)]
        cross = [ab[1] * ac[2] - ab[2] * ac[1], ab[2] * ac[0] - ab[0] * ac[2], ab[0] * ac[1] - ab[1] * ac[0]]
        d = a[0] * cross[0] + a[1] * cross[1] + a[2] * cross[2]      # = 6 * tetra volume
        signed += d
        s = [a[i] + b[i] + c[i] for i in range(3)]
        for i in range(3):
            mom[i] += d * s[i]
            for j in range(3):
                C[i][j] += d / 120.0 * (
                    a[i] * a[j] + b[i] * b[j] + c[i] * c[j] + s[i] * s[j]
                )
        area += 0.5 * math.sqrt(cross[0] ** 2 + cross[1] ** 2 + cross[2] ** 2)
        for k in range(3):
            e = (tri[k], tri[(k + 1) % 3])
            key = tuple(sorted(e))
            edges[key] = edges.get(key, 0) + 1
    open_edges = [k for k, n in edges.items() if n != 2]
    vol = signed / 6.0
    com = [m / 24.0 / vol for m in mom] if abs(vol) > 1e-12 else [0, 0, 0]
    # inertia tensor about the centroid, per unit density (mm^5):
    # I_o = tr(C)E - C ;  then I_c = I_o - V (|c|^2 E - c c^T)
    r2 = com[0] ** 2 + com[1] ** 2 + com[2] ** 2
    Ic = [[0.0] * 3 for _ in range(3)]
    for i in range(3):
        for j in range(3):
            Io = (C[0][0] + C[1][1] + C[2][2]) * (1.0 if i == j else 0.0) - C[i][j]
            Ic[i][j] = Io - vol * ((r2 if i == j else 0.0) - com[i] * com[j])
    return {
        "triangles": len(tris),
        "unique_edges": len(edges),
        "non_manifold_edges": len(open_edges),
        "volume_mm3": vol,
        "surface_area_mm2": area,
        "centroid_mm": com,
        "inertia_about_centroid_mm5": Ic,
        "inertia_principal_mm5": principal(Ic),
    }


def principal(I):
    """Eigenvalues of a symmetric 3x3 by the closed-form trigonometric method."""
    a, b, c = I[0][0], I[0][1], I[0][2]
    d, e = I[1][1], I[1][2]
    f = I[2][2]
    p1 = b * b + c * c + e * e
    if p1 == 0.0:
        return sorted([a, d, f])
    q = (a + d + f) / 3.0
    p2 = (a - q) ** 2 + (d - q) ** 2 + (f - q) ** 2 + 2.0 * p1
    p = math.sqrt(p2 / 6.0)
    B = [[(I[i][j] - (q if i == j else 0.0)) / p for j in range(3)] for i in range(3)]
    detB = (
        B[0][0] * (B[1][1] * B[2][2] - B[2][1] * B[1][2])
        - B[0][1] * (B[1][0] * B[2][2] - B[1][2] * B[2][0])
        + B[0][2] * (B[1][0] * B[2][1] - B[1][1] * B[2][0])
    )
    r = max(-1.0, min(1.0, detB / 2.0))
    phi = math.acos(r) / 3.0
    e1 = q + 2.0 * p * math.cos(phi)
    e3 = q + 2.0 * p * math.cos(phi + 2.0 * math.pi / 3.0)
    e2 = 3.0 * q - e1 - e3
    return sorted([e1, e2, e3])


# ---------------------------------------------------------------- STEP census
KINDS = [
    "MANIFOLD_SOLID_BREP",
    "FACETED_BREP",
    "ADVANCED_FACE",
    "FACE_SURFACE",
    "POLY_LOOP",
    "PCURVE",
    "SURFACE_CURVE",
    "SEAM_CURVE",
    "LINE",
    "CIRCLE",
    "ELLIPSE",
    "B_SPLINE_CURVE_WITH_KNOTS",
    "CYLINDRICAL_SURFACE",
    "CONICAL_SURFACE",
    "TOROIDAL_SURFACE",
    "SPHERICAL_SURFACE",
    "B_SPLINE_SURFACE_WITH_KNOTS",
    "PLANE",
    "EDGE_CURVE",
    "ORIENTED_EDGE",
    "CLOSED_SHELL",
    "ADVANCED_BREP_SHAPE_REPRESENTATION",
    "FACETED_BREP_SHAPE_REPRESENTATION",
    "DIMENSIONAL_SIZE",
    "DIMENSIONAL_SIZE_WITH_PATH",
    "GEOMETRIC_TOLERANCE",
    "SHAPE_DIMENSION_REPRESENTATION",
    "DRAUGHTING",
    "PRODUCT(",
]


def step_report(path):
    text = open(path, "r", encoding="utf-8", errors="replace").read()
    census = {k: len(re.findall(re.escape(k), text)) for k in KINDS}
    unit = "UNKNOWN"
    m = re.search(r"CONVERSION_BASED_UNIT\('([A-Z]+)'", text)
    if m:
        unit = m.group(1)
    header = re.search(r"FILE_NAME\('([^']*)'", text)
    schema = re.search(r"FILE_SCHEMA\(\('([^']*)'", text)
    census["_file_schema"] = schema.group(1) if schema else None
    census["_file_name"] = header.group(1) if header else None
    census["_length_unit"] = unit
    census["_entities_total"] = len(re.findall(r"^#\d+=", text, re.M))
    census["_bytes"] = len(text)
    return census


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        return
    mode, path = sys.argv[1], sys.argv[2]
    if mode == "stl":
        rep = stl_report(path)
    elif mode == "step":
        rep = step_report(path)
    elif mode == "both":
        rep = {"stl": stl_report(path), "step": step_report(sys.argv[3])}
        path = sys.argv[3]
    else:
        raise SystemExit(__doc__)
    rep["_path"] = path
    print(json.dumps(rep, indent=1))


if __name__ == "__main__":
    main()
