#!/usr/bin/env python
"""Independent mass-properties / topology check of an exported STL.

Nothing here uses the CAD kernel: the file is parsed with the standard library
and the moments are integrated from the triangle soup (divergence theorem).
Reports volume, centroid, surface area, inertia about the centroid (unit
density), bbox, triangle count, degenerate triangles and manifold status.

  python stl_analyze.py part.stl [--json out.json]
"""
import json
import math
import sys
from collections import defaultdict


def parse_stl(path):
    tris = []
    with open(path, "r", encoding="utf-8", errors="replace") as fh:
        head = fh.readline()
    if head.strip().lower().startswith("solid") and "facet" in open(path, "r", errors="replace").read(4000).lower():
        cur = []
        for line in open(path, "r", encoding="utf-8", errors="replace"):
            s = line.strip()
            if s.startswith("vertex"):
                p = s.split()
                cur.append((float(p[1]), float(p[2]), float(p[3])))
                if len(cur) == 3:
                    tris.append(tuple(cur))
                    cur = []
        return tris, "ascii"
    # binary STL
    import struct

    data = open(path, "rb").read()
    if len(data) < 84:
        raise SystemExit("file too small for a binary STL")
    n = struct.unpack("<I", data[80:84])[0]
    tris = []
    off = 84
    if 84 + n * 50 == len(data):
        for _ in range(n):
            vals = struct.unpack("<12fH", data[off : off + 50])
            off += 50
            tris.append((vals[3:6], vals[6:9], vals[9:12]))
        return tris, "binary"
    raise SystemExit("cannot identify STL flavour (%d bytes)" % len(data))


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def analyze(tris):
    vol = 0.0
    comx = comy = comz = 0.0
    area = 0.0
    bmin = [float("inf")] * 3
    bmax = [float("-inf")] * 3
    degenerate = 0
    edges = defaultdict(int)
    # second moments about the origin (unit density): Ixx = int(y^2+z^2)dV etc.
    Ixx = Iyy = Izz = Ixy = Ixz = Iyz = 0.0
    # tetra <o,a,b,c>: signed volume, first and second moments (standard formulas)
    for tri in tris:
        a, b, c = tri
        for p in (a, b, c):
            for k in range(3):
                bmin[k] = min(bmin[k], p[k])
                bmax[k] = max(bmax[k], p[k])
        cr = cross(sub(b, a), sub(c, a))
        n = math.sqrt(dot(cr, cr))
        if n < 1e-14:
            degenerate += 1
        else:
            area += 0.5 * n
        dv = dot(a, cross(b, c)) / 6.0
        vol += dv
        comx += dv * (a[0] + b[0] + c[0]) / 4.0
        comy += dv * (a[1] + b[1] + c[1]) / 4.0
        comz += dv * (a[2] + b[2] + c[2]) / 4.0
        # inertia of a tetra about origin, unit density.
        # NOTE: the centroid accumulators above are cx/cy/cz, so the cube's
        # coordinates must use different names (a_, b_, c_) or they would be
        # silently folded into the centroid accumulator.
        ax, ay, az = a
        bx, by, bz = b
        cx2, cy2, cz2 = c
        # formula: int x^2 dV = V/10*(a_x^2+b_x^2+c_x^2+a_x b_x+a_x c_x+b_x c_x)
        Ixx += dv * (ay * ay + by * by + cy2 * cy2 + ay * by + ay * cy2 + by * cy2) / 10.0 + \
               dv * (az * az + bz * bz + cz2 * cz2 + az * bz + az * cz2 + bz * cz2) / 10.0
        Iyy += dv * (ax * ax + bx * bx + cx2 * cx2 + ax * bx + ax * cx2 + bx * cx2) / 10.0 + \
               dv * (az * az + bz * bz + cz2 * cz2 + az * bz + az * cz2 + bz * cz2) / 10.0
        Izz += dv * (ax * ax + bx * bx + cx2 * cx2 + ax * bx + ax * cx2 + bx * cx2) / 10.0 + \
               dv * (ay * ay + by * by + cy2 * cy2 + ay * by + ay * cy2 + by * cy2) / 10.0
        Ixy += -dv * (2 * ax * ay + ax * by + ay * bx + 2 * bx * by + bx * cy2 + by * cx2 + 2 * cx2 * cy2 + cx2 * ay + cy2 * ax) / 20.0
        Ixz += -dv * (2 * ax * az + ax * bz + az * bx + 2 * bx * bz + bx * cz2 + bz * cx2 + 2 * cx2 * cz2 + cx2 * az + cz2 * ax) / 20.0
        Iyz += -dv * (2 * ay * az + ay * bz + az * by + 2 * by * bz + by * cz2 + bz * cy2 + 2 * cy2 * cz2 + cy2 * az + cz2 * ay) / 20.0
        for e in ((a, b), (b, c), (c, a)):
            key = tuple(sorted(e))
            edges[key] += 1

    non_manifold = sum(1 for c in edges.values() if c > 2)
    boundary = sum(1 for c in edges.values() if c == 1)
    if abs(vol) > 1e-9:
        com = (comx / vol, comy / vol, comz / vol)
    else:
        com = (0.0, 0.0, 0.0)
    # centroidal inertia by parallel axis
    def shift(I, u, v):
        return I - vol * u * v

    c = com
    Ic = [
        [Ixx - vol * (c[1] ** 2 + c[2] ** 2), Ixy + vol * c[0] * c[1], Ixz + vol * c[0] * c[2]],
        [Ixy + vol * c[0] * c[1], Iyy - vol * (c[0] ** 2 + c[2] ** 2), Iyz + vol * c[1] * c[2]],
        [Ixz + vol * c[0] * c[2], Iyz + vol * c[1] * c[2], Izz - vol * (c[0] ** 2 + c[1] ** 2)],
    ]
    return {
        "triangles": len(tris),
        "degenerate_triangles": degenerate,
        "volume_mm3": vol,
        "abs_volume_mm3": abs(vol),
        "surface_area_mm2": area,
        "centroid_mm": list(com),
        "bbox_min_mm": bmin,
        "bbox_max_mm": bmax,
        "inertia_centroidal_mm5": Ic,
        "non_manifold_edges": non_manifold,
        "boundary_edges": boundary,
        "unique_edges": len(edges),
        "closed_2manifold": (non_manifold == 0 and boundary == 0),
    }


def main():
    path = sys.argv[1]
    out = None
    if "--json" in sys.argv:
        out = sys.argv[sys.argv.index("--json") + 1]
    tris, flavour = parse_stl(path)
    rep = analyze(tris)
    rep["flavour"] = flavour
    rep["file"] = path
    print(json.dumps(rep, indent=1))
    if out:
        json.dump(rep, open(out, "w"), indent=1)
    # exit code 40 when the mesh is not a closed 2-manifold (parity check by the caller)
    sys.exit(0 if rep["closed_2manifold"] else 40)


if __name__ == "__main__":
    main()
