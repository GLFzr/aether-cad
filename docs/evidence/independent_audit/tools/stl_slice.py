#!/usr/bin/env python
"""Slice an STL at a given Z and report the cross-section bbox / area estimate.

Used where the MCP exact section cut is unavailable (e.g. the OCCT-mode build).
  python stl_slice.py part.stl 20.0 [--step 0.01]
"""
import sys

from stl_analyze import parse_stl


def slice_at(tris, z):
    pts = []
    segs = []
    for a, b, c in tris:
        pts_abc = [a, b, c]
        zs = [p[2] for p in pts_abc]
        d = [(p[2] - z) for p in pts_abc]
        if (d[0] > 0 and d[1] > 0 and d[2] > 0) or (d[0] < 0 and d[1] < 0 and d[2] < 0):
            continue
        hit = []
        for i in range(3):
            j = (i + 1) % 3
            p, q = pts_abc[i], pts_abc[j]
            dp, dq = d[i], d[j]
            if dp == 0:
                hit.append((p[0], p[1]))
            elif dp * dq < 0:
                t = dp / (dp - dq)
                hit.append((p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])))
            elif dp == 0 and dq == 0:
                hit.append((p[0], p[1]))
                hit.append((q[0], q[1]))
        if len(hit) >= 2:
            segs.append((hit[0], hit[1]))
            pts.extend(hit[:2])
    if not pts:
        return None
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    # shoelace area of the segment cloud in traversal-free order is meaningless for
    # concave sections; report the convex hull area and the bbox instead.
    area = hull_area(pts)
    per = 0.0
    for a, b in segs:
        per += ((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2) ** 0.5
    return {
        "z": z,
        "n_segments": len(segs),
        "bbox": [min(xs), min(ys), max(xs), max(ys)],
        "width": max(xs) - min(xs),
        "depth": max(ys) - min(ys),
        "hull_area": area,
        "chord_perimeter": per,
        "n_points": len(pts),
    }


def hull_area(pts):
    p = sorted(set(pts))
    if len(p) < 3:
        return 0.0

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    lower = []
    for q in p:
        while len(lower) >= 2 and cross(lower[-2], lower[-1], q) <= 0:
            lower.pop()
        lower.append(q)
    upper = []
    for q in reversed(p):
        while len(upper) >= 2 and cross(upper[-2], upper[-1], q) <= 0:
            upper.pop()
        upper.append(q)
    h = lower[:-1] + upper[:-1]
    return abs(sum(h[i][0] * h[(i + 1) % len(h)][1] - h[(i + 1) % len(h)][0] * h[i][1] for i in range(len(h)))) / 2


def main():
    path = sys.argv[1]
    zs = [float(v) for v in sys.argv[2:] if not v.startswith("--")]
    tris, _ = parse_stl(path)
    for z in zs:
        r = slice_at(tris, z)
        if r is None:
            print("z=%.3f  empty" % z)
        else:
            print(
                "z=%7.3f  w=%9.4f d=%9.4f  bbox=(%.4f,%.4f,%.4f,%.4f)  hull_area=%10.3f  segs=%d"
                % (z, r["width"], r["depth"], r["bbox"][0], r["bbox"][1], r["bbox"][2], r["bbox"][3], r["hull_area"], r["n_segments"])
            )


if __name__ == "__main__":
    main()
