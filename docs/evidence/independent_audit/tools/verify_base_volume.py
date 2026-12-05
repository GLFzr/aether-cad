#!/usr/bin/env python
"""Closed-form volume chain for HTC180-BASE (analytic baseline variant).

Kernel draft model (crates/aether-kernel/src/brep.rs::extrude_polygon_brep) moves
each profile vertex along the corner bisector by  distance*tan(draft); for a
rectangular section every face retreats by only tan(draft)*cos(45 deg).  So the
software-effective per-face draft slope is

    a_eff = tan(draft_deg) * cos(pi/4)          = 0.0185162  (1.0608 deg at 1.5 deg nominal)

The chain below predicts the volume the software *should* produce if its boolean
arithmetic were exact.  Curved cuts are predicted twice: "exact" (true cylinder)
and "40-gon" (0.5*40*r^2*sin(2pi/40)*h, the proxy the boolean path appears to use).
"""
import json
import math
import sys

D2R = math.pi / 180.0
draft = 1.5
a_eff = math.tan(draft * D2R) * math.cos(math.pi / 4)
a_nom = math.tan(draft * D2R)


def prism_vol(w, d, h, a):
    return w * d * h - a * (w + d) * h * h + (4.0 * a * a / 3.0) * h ** 3


def frustum_vol(r1, r2, h):
    return math.pi * h * (r1 * r1 + r1 * r2 + r2 * r2) / 3.0


def cyl(r, h):
    return math.pi * r * r * h


def cyl40(r, h):
    return 0.5 * 40 * r * r * math.sin(2 * math.pi / 40) * h


def chain(a):
    c = {}
    c[0] = ("outer drafted prism", prism_vol(180, 110, 30, a))
    c[1] = ("cavity drafted prism", prism_vol(174, 104, 27.5, a))
    c[2] = ("hull = 0 - 1", c[0][1] - c[1][1])
    v_frust = frustum_vol(3.2, 2.95, 5.5)
    r_25 = 3.2 + (2.95 - 3.2) * (0.5 / 5.5)
    v_buried = frustum_vol(3.2, r_25, 0.5)
    for k in range(4):
        c[3 + k] = ("boss frustum %d" % k, v_frust)
    c[7] = c[8] = c[9] = ("rib prism", 0.8 * 106.0 * 5.3)
    c[10] = ("groove outer prism", (180 - 2 * 1.43) * (110 - 2 * 1.43) * 1.9)
    c[11] = ("groove inner prism", (180 - 2 * 2.63) * (110 - 2 * 2.63) * 1.9)
    c[12] = ("groove ring", c[10][1] - c[11][1])
    for k in range(4):
        c[13 + k] = ("boss union %d (net)" % k, v_frust - v_buried)
    v_rib_wall = 2 * 0.8 * (4.8 + a * 4.8 * 4.8 / 2.0)   # z 2.5..7.3 inside the walls
    for k in range(3):
        c[17 + k] = ("rib union %d (net)" % k, 0.8 * 106.0 * 5.3 - 0.8 * 106.0 * 0.5 - v_rib_wall)
    ring_area = (180 - 2 * 1.43) * (110 - 2 * 1.43) - (180 - 2 * 2.63) * (110 - 2 * 2.63)
    c[20] = ("groove cut", -ring_area * 0.9)
    for k in range(4):
        c[21 + k] = ("boss pilot %d" % k, -cyl40(1.25, 4.0))
    c[25] = c[26] = ("floor hole", -cyl40(2.1, 2.5))
    t_wall = 3.0 + a * (18.0 - 2.5) - a * 18.0
    c[27] = ("side gland D10", -cyl40(5.0, t_wall))
    return c


def main():
    a = a_eff
    c = chain(a)
    ring_area = (180 - 2 * 1.43) * (110 - 2 * 1.43) - (180 - 2 * 2.63) * (110 - 2 * 2.63)
    total = sum(v for _, v in c.values() if _ not in ("hull = 0 - 1",))
    # 'hull' is informational only; the sum of raw feature deltas is what matters:
    total = (
        c[0][1] - c[1][1]
        + 4 * c[3][1] - 4 * frustum_vol(3.2, 3.2 + (2.95 - 3.2) * 0.5 / 5.5, 0.5)
        + 3 * (0.8 * 106 * 5.3 - 0.8 * 106 * 0.5 - (2 * 0.8 * (4.8 + a * 4.8 * 4.8 / 2)))
        - (c[10][1] - c[11][1])
        + ring_area * 0.9
        - 4 * cyl40(1.25, 4.0)
        - 2 * cyl40(2.1, 2.5)
        - cyl40(5.0, 3.0 + a * (18.0 - 2.5) - a * 18.0)
    )
    print("a_eff = %.8f -> effective draft %.4f deg (drawing asks %.4f deg)"
          % (a, math.degrees(math.atan(a)), math.degrees(math.atan(a_nom))))
    print("predicted final volume (mixed exact/40-gon chain) = %.3f mm3" % total)
    print("predicted with true cylinders instead of 40-gon   = %.3f mm3"
          % (total - 4 * cyl(1.25, 4.0) + 4 * cyl40(1.25, 4.0)
             - 2 * cyl(2.1, 2.5) + 2 * cyl40(2.1, 2.5)
             - cyl(5.0, 3.0 + a * 15.5 - a * 18.0) + cyl40(5.0, 3.0 + a * 15.5 - a * 18.0)))
    print()
    print("%-3s %-26s %14s %14s %10s" % ("i", "feature", "dV_kernel", "dV_pred", "rel%"))
    for k in sorted(c):
        label, exp = c[k]
        print("%-3d %-26s %14s %14.4f" % (k, label, "-", exp))
    if len(sys.argv) > 1:
        rep = json.load(open(sys.argv[1]))
        snaps = rep["evaluate"]["summary"]["steps"]
        print()
        print("kernel final volume = %.3f mm3" % snaps[-1]["vol_after"])
        print()
        print("%-3s %-26s %14s %14s %10s" % ("i", "feature", "dV_kernel", "dV_pred", "rel%"))
        for s in snaps:
            k = s["i"]
            got = s["dvol"] if s["dvol"] is not None else 0.0
            if k not in c:
                print("%-3d %-26s %14.4f %14s" % (k, s["feature"], got, "-"))
                continue
            label, exp = c[k]
            rel = 100 * (got - exp) / exp if abs(exp) > 1e-12 else 0.0
            print("%-3d %-26s %14.4f %14.4f %+9.4f%%" % (k, s["feature"], got, exp, rel))


if __name__ == "__main__":
    main()
