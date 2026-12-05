#!/usr/bin/env python
"""Section-contour diagnostics from aether_render_section_cut JSON.

Subcommands:
  draft  <mcp_secXX.json>                      measure the taper of a rectangular prism
  rect   <mcp_secXX.json>                      report bbox/area/perimeter vs the polygon
  corner <mcp_secXX.json> --rect W D --r R --quad q
                                               fit a corner profile against a true R arc
  wall   <mcp_secXX.json>                      polygon offset / wall-thickness estimate
"""
import argparse
import json
import math
import sys


def load(path):
    d = json.load(open(path, "r", encoding="utf-8"))
    return d["result"] if "result" in d else d


def hull_area(pts):
    p = sorted(pts)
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


def cmd_draft(path, z0=None, z1=None):
    r = load(path)
    z = r["section_z_mm"]
    xs = [p[0] for c in r["contours"] for p in c]
    ys = [p[1] for c in r["contours"] for p in c]
    print(
        "z=%.3f area=%.4f perim=%.4f contours=%d bbox=(%.4f,%.4f)-(%.4f,%.4f) width=%.4f depth=%.4f"
        % (
            z,
            r["area_mm2"],
            r["perimeter_mm"],
            r["contour_count"],
            min(xs),
            min(ys),
            max(xs),
            max(ys),
            max(xs) - min(xs),
            max(ys) - min(ys),
        )
    )
    return r


def cmd_rect(path):
    r = load(path)
    print(json.dumps({k: r[k] for k in ("section_z_mm", "area_mm2", "perimeter_mm", "contour_count")}, indent=1))


def cmd_corner(path, rect, r0, quad):
    """Check every contour point in one corner window against the ideal R arc."""
    res = load(path)
    W, D = rect
    xs = [p[0] for c in res["contours"] for p in c]
    ys = [p[1] for c in res["contours"] for p in c]
    x0, y0 = min(xs), min(ys)
    x1, y1 = max(xs), max(ys)
    # corner centre for a rounded rect corner
    if quad == "bl":
        cx, cy = x0 + r0, y0 + r0
        sel = lambda p: p[0] < x0 + r0 + 1e-9 and p[1] < y0 + r0 + 1e-9
    elif quad == "br":
        cx, cy = x1 - r0, y0 + r0
        sel = lambda p: p[0] > x1 - r0 - 1e-9 and p[1] < y0 + r0 + 1e-9
    elif quad == "tr":
        cx, cy = x1 - r0, y1 - r0
        sel = lambda p: p[0] > x1 - r0 - 1e-9 and p[1] > y1 - r0 - 1e-9
    else:
        cx, cy = x0 + r0, y1 - r0
        sel = lambda p: p[0] < x0 + r0 + 1e-9 and p[1] > y1 - r0 - 1e-9
    pts = [(p[0], p[1]) for c in res["contours"] for p in c if sel(p)]
    if not pts:
        print("no points in corner window")
        return
    # distance from corner centre; ideal = r0 (outer corner of the material)
    ds = [math.hypot(p[0] - cx, p[1] - cy) for p in pts]
    print("corner %s: %d pts in window" % (quad, len(pts)))
    print("  radius from corner centre: min=%.6f max=%.6f mean=%.6f  (ideal %.6f)" % (min(ds), max(ds), sum(ds) / len(ds), r0))
    print("  radial deviation from ideal arc: min=%.6f max=%.6f" % (min(ds) - r0, max(ds) - r0))
    # fit a line to the two extreme points to expose the 2-segment (bevel) profile
    # sort by angle around the corner centre
    pts_sorted = sorted(pts, key=lambda p: math.atan2(p[1] - cy, p[0] - cx))
    # detect piecewise-linear: consecutively collinear runs
    def collinear(a, b, c, tol=1e-3):
        ax, ay = b[0] - a[0], b[1] - a[1]
        bx, by = c[0] - b[0], c[1] - b[1]
        n1 = math.hypot(ax, ay)
        n2 = math.hypot(bx, by)
        if n1 < 1e-9 or n2 < 1e-9:
            return True
        cr = abs(ax * by - ay * bx) / (n1 * n2)
        return cr < tol

    runs = []
    cur = [pts_sorted[0]]
    for p in pts_sorted[1:]:
        if len(cur) >= 2 and not collinear(cur[-2], cur[-1], p):
            runs.append(cur)
            cur = [cur[-1], p]
        else:
            cur.append(p)
    runs.append(cur)
    print("  %d straight run(s) detected:" % len(runs))
    for i, run in enumerate(runs):
        a, b = run[0], run[-1]
        ang = math.degrees(math.atan2(b[1] - a[1], b[0] - a[0])) if len(run) >= 2 else 0.0
        print(
            "    run %d: %d pts  (%.4f,%.4f)->(%.4f,%.4f)  len=%.4f  dir=%.2f deg"
            % (i, len(run), a[0], a[1], b[0], b[1], math.hypot(b[0] - a[0], b[1] - a[1]), ang)
        )
    print("  all corner points (first 24):")
    for p in pts_sorted[:24]:
        print("    (%.6f, %.6f) r=%.6f" % (p[0], p[1], math.hypot(p[0] - cx, p[1] - cy)))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd")
    ap.add_argument("path")
    ap.add_argument("--rect", nargs=2, type=float, default=[100.0, 80.0])
    ap.add_argument("--r", type=float, default=6.0)
    ap.add_argument("--quad", default="bl")
    a = ap.parse_args()
    if a.cmd == "draft":
        cmd_draft(a.path)
    elif a.cmd == "rect":
        cmd_rect(a.path)
    elif a.cmd == "corner":
        cmd_corner(a.path, a.rect, a.r, a.quad)
    else:
        raise SystemExit("unknown cmd")


if __name__ == "__main__":
    main()
