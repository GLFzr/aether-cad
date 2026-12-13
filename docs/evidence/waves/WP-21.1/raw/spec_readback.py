"""Independent, spec-semantics read-back of the two DXF files WP-21.1 exports (review B1 / B2).

Deliberately re-implements the DXF group-code parsing from the Autodesk DXF reference instead of
reusing anything from the Rust side:

    SPLINE: 70 = flags (1 closed, 2 periodic, 4 rational, 8 planar, 16 linear), 71 = degree,
            72 = number of knots, 73 = number of control points, 74 = number of fit points,
            40 = knot values, 41 = weights (rational only), 42/43/44 = tolerances,
            10/20/30 = control points.
    ARC:    10/20 = centre, 40 = radius, 50/51 = start/end angle in DEGREES.
    CIRCLE: 10/20 = centre, 40 = radius.

Usage: python spec_readback.py <raw dir>
"""

import math
import sys
import io
import os


def entities(text):
    lines = text.split("\n")
    out = []
    current = None
    i = 0
    while i + 1 < len(lines):
        code = lines[i].strip()
        value = lines[i + 1].strip()
        i += 2
        try:
            code = int(code)
        except ValueError:
            continue
        if code == 0:
            if current:
                out.append(current)
            current = (value, [])
        elif current is not None:
            current[1].append((code, value))
    if current:
        out.append(current)
    return out


def values(groups, code):
    return [v for (c, v) in groups if c == code]


def number(groups, code, default=None):
    got = values(groups, code)
    return float(got[0]) if got else default


def read_spline(path):
    text = io.open(path, encoding="utf-8", errors="replace").read()
    ens = entities(text)
    splines = [g for (n, g) in ens if n == "SPLINE"]
    print("== %s: %d entities, %d SPLINE records" % (os.path.basename(path), len(ens), len(splines)))
    report = []
    for index, groups in enumerate(splines):
        flags = int(number(groups, 70))
        degree = int(number(groups, 71))
        knots = [float(v) for v in values(groups, 40)]
        weights = [float(v) for v in values(groups, 41)]
        cx = [float(v) for v in values(groups, 10)]
        cy = [float(v) for v in values(groups, 20)]
        declared_knots = int(number(groups, 72))
        declared_ctrl = int(number(groups, 73))
        fit = int(number(groups, 74, 0))
        checks = [
            ("70 flags", flags, "rational" if flags & 4 else "polynomial"),
            ("71 degree", degree, "-"),
            ("72 knots (declared)", declared_knots, "-"),
            ("73 control points (declared)", declared_ctrl, "-"),
            ("74 fit points", fit, "-"),
            ("len(40 knots)", len(knots), "-"),
            ("len(41 weights)", len(weights), "-"),
            ("len(10 control x)", len(cx), "-"),
            ("len(20 control y)", len(cy), "-"),
        ]
        ok = (
            declared_knots == len(knots) == declared_ctrl + degree + 1
            and declared_ctrl == len(cx) == len(cy)
            and (not (flags & 4) or len(weights) == declared_ctrl)
        )
        print("  SPLINE %d: %s" % (index, "SPEC-CONSISTENT" if ok else "SPEC-INCONSISTENT"))
        for label, value, note in checks:
            print("    %-28s %-8s %s" % (label, value, note))
        if knots:
            print("    40 knot values            %s" % (",".join("%.6g" % k for k in knots)))
        if cx:
            print("    control points            %s" % (", ".join("(%.6f, %.6f)" % (x, y) for x, y in zip(cx, cy))))
        report.append(ok)
    return all(report) if report else False


def read_detail(path):
    text = io.open(path, encoding="utf-8", errors="replace").read()
    ens = entities(text)
    circles = [(n, g) for (n, g) in ens if n == "CIRCLE"]
    arcs = [(n, g) for (n, g) in ens if n == "ARC"]
    boundary = None
    for (_, groups) in circles:
        if "FRAME" in values(groups, 8):
            boundary = (number(groups, 10), number(groups, 20), number(groups, 40))
    print("== %s: %d CIRCLE, %d ARC" % (os.path.basename(path), len(circles), len(arcs)))
    if boundary is None:
        print("  no boundary circle on the FRAME layer")
        return False
    bx, by, br = boundary
    print("  boundary circle            centre (%.6f, %.6f) radius %.6f" % (bx, by, br))
    worst = 0.0
    ok = True
    for index, (_, groups) in enumerate(arcs):
        cx, cy, r = number(groups, 10), number(groups, 20), number(groups, 40)
        start, end = number(groups, 50), number(groups, 51)
        distances = []
        for angle in (start, end):
            rad = math.radians(angle)
            px, py = cx + r * math.cos(rad), cy + r * math.sin(rad)
            distances.append(math.hypot(px - bx, py - by))
        worst = max(worst, max(distances))
        inside = max(distances) <= br + 1e-6
        ok = ok and inside
        print(
            "  ARC %d: centre (%.6f, %.6f) r %.6f  %g..%g deg  end distances %.6f / %.6f  %s"
            % (index, cx, cy, r, start, end, distances[0], distances[1], "inside" if inside else "OUTSIDE")
        )
    print("  max end-point distance      %.6f mm  (boundary radius %.6f mm, limit %.6f)"
          % (worst, br, br + 1e-6))
    return ok


def census(path):
    """Entity census + the numbers the criteria quote, read from the file (not from memory)."""
    text = io.open(path, encoding="utf-8", errors="replace").read()
    ens = entities(text)
    counts = {}
    for (name, _) in ens:
        counts[name] = counts.get(name, 0) + 1
    print("== %s: %d entities" % (os.path.basename(path), len(ens)))
    for kind in sorted(counts):
        print("    %-12s %d" % (kind, counts[kind]))
    for (name, groups) in ens:
        if name == "ARC":
            print("  ARC        radius %.6f  %g..%g deg  centre (%.6f, %.6f)"
                  % (number(groups, 40), number(groups, 50), number(groups, 51),
                     number(groups, 10), number(groups, 20)))
        elif name == "ELLIPSE":
            mx, my = number(groups, 11), number(groups, 21)
            major = math.hypot(mx, my)
            ratio = number(groups, 40)
            print("  ELLIPSE    major %.6f  minor/major %.6f  (1/sqrt3 = %.6f, delta %.2e)"
                  % (major, ratio, 1.0 / math.sqrt(3.0), abs(ratio - 1.0 / math.sqrt(3.0))))
        elif name == "CIRCLE":
            print("  CIRCLE     radius %.6f  centre (%.6f, %.6f)"
                  % (number(groups, 40), number(groups, 10), number(groups, 20)))
    return counts


if __name__ == "__main__":
    raw = sys.argv[1] if len(sys.argv) > 1 else "."
    census(os.path.join(raw, "wp_21_1_drawing.dxf"))
    ok_spline = read_spline(os.path.join(raw, "wp_21_1_drawing.dxf"))
    ok_detail = read_detail(os.path.join(raw, "wp_21_1_detail.dxf"))
    print("== verdict: SPLINE %s / detail %s" % ("OK" if ok_spline else "FAIL", "OK" if ok_detail else "FAIL"))
    sys.exit(0 if (ok_spline and ok_detail) else 1)
